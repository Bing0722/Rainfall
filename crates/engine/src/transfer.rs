//! Validate every representation before submitting its bytes to the writer.
mod parallel;
pub(crate) use parallel::Prepared;
mod range;
use crate::{
    SegmentPlanner,
    writer::{MAX_BLOCK, Position, Run, WriteError, Writer},
};
use rainfall_domain::SegmentMap;
pub use range::Resume;
use reqwest::{Client, Response, StatusCode, Url, header, redirect, retry};
use std::{fs::File, time::Duration};
use thiserror::Error;
use tokio::time::timeout;

const CONNECT: Duration = Duration::from_secs(15);
const HEADERS: Duration = Duration::from_secs(30);
const IDLE: Duration = Duration::from_secs(60);
const MAX_REDIRECTS: usize = 3;

#[derive(Debug, Error)]
pub enum TransferError {
    #[error("interrupted by control request")]
    Interrupted,
    #[error("resource must be downloaded again")]
    Restart,
    #[error("invalid HTTP URL or redirect")]
    InvalidUrl,
    #[error("too many redirects")]
    TooManyRedirects,
    #[error("HTTP status {0}")]
    Status(StatusCode),
    #[error("invalid full response")]
    InvalidResponse,
    #[error("range body ended prematurely")]
    Incomplete,
    #[error("network timeout")]
    Timeout,
    #[error("HTTP transfer failed")]
    Network(#[source] reqwest::Error),
    #[error(transparent)]
    Write(#[from] WriteError),
}

impl From<reqwest::Error> for TransferError {
    fn from(error: reqwest::Error) -> Self {
        if error.is_timeout() {
            Self::Timeout
        } else {
            Self::Network(error.without_url())
        }
    }
}

/// Reuse the pool across runs. Only the scheduler may initiate another attempt.
#[derive(Clone)]
pub struct HttpClient(Client);

impl HttpClient {
    pub fn new() -> Result<Self, TransferError> {
        Self::build(Client::builder())
    }

    fn build(builder: reqwest::ClientBuilder) -> Result<Self, TransferError> {
        Ok(Self(
            builder
                .redirect(redirect::Policy::none())
                .retry(retry::never())
                .connect_timeout(CONNECT)
                .no_gzip()
                .no_brotli()
                .no_deflate()
                .no_zstd()
                .build()?,
        ))
    }

    pub async fn open_full(&self, address: &str) -> Result<FullResponse, TransferError> {
        let response = self.request(address, reqwest::Method::GET, None).await?;
        if response.status() != StatusCode::OK {
            return Err(TransferError::Status(response.status()));
        }
        FullResponse::validate(response)
    }

    async fn request(
        &self,
        address: &str,
        method: reqwest::Method,
        range: Option<(&str, Option<&str>)>,
    ) -> Result<Response, TransferError> {
        let mut url = Url::parse(address).map_err(|_| TransferError::InvalidUrl)?;
        let mut previous = None;
        for _ in 0..=MAX_REDIRECTS {
            if !matches!(url.scheme(), "http" | "https")
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return Err(TransferError::InvalidUrl);
            }
            url.set_fragment(None);
            let mut request = self
                .0
                .request(method.clone(), url.clone())
                .header(header::ACCEPT_ENCODING, "identity");
            if let Some((bytes, validator)) = range {
                request = request.header(header::RANGE, bytes);
                if let Some(token) = validator {
                    request = request.header(header::IF_RANGE, token);
                }
            }
            if let Some(referer) = previous {
                request = request.header(header::REFERER, referer);
            }
            let response = timeout(HEADERS, request.send())
                .await
                .map_err(|_| TransferError::Timeout)??;
            match response.status() {
                StatusCode::MOVED_PERMANENTLY
                | StatusCode::FOUND
                | StatusCode::SEE_OTHER
                | StatusCode::TEMPORARY_REDIRECT
                | StatusCode::PERMANENT_REDIRECT => {
                    let target = response
                        .headers()
                        .get(header::LOCATION)
                        .and_then(|h| h.to_str().ok())
                        .and_then(|location| url.join(location).ok())
                        .ok_or(TransferError::InvalidUrl)?;
                    previous = if url.origin() == target.origin() {
                        Some(url.to_string())
                    } else if url.scheme() == "https" && target.scheme() == "http" {
                        None
                    } else {
                        Some(format!("{}/", url.origin().ascii_serialization()))
                    };
                    url = target;
                }
                _ => return Ok(response),
            }
        }
        Err(TransferError::TooManyRedirects)
    }
}

/// Headers have been checked before the caller reserves a new target.
pub struct FullResponse {
    response: Response,
    total: Option<i64>,
    offset: i64,
    validator: Option<String>,
}

/// Even on interruption the caller receives only offsets confirmed after drain.
#[derive(Debug)]
pub struct TransferReport {
    pub run: Run,
    pub segments: SegmentMap,
    pub outcome: Result<(), TransferError>,
}

impl FullResponse {
    fn validate(response: Response) -> Result<Self, TransferError> {
        let headers = response.headers();
        if headers.contains_key(header::CONTENT_RANGE) {
            return Err(TransferError::InvalidResponse);
        }
        let total = response
            .content_length()
            .map(i64::try_from)
            .transpose()
            .map_err(|_| TransferError::InvalidResponse)?;
        if headers.contains_key(header::CONTENT_LENGTH) && total.is_none() {
            return Err(TransferError::InvalidResponse);
        }
        Ok(Self {
            response,
            total,
            offset: 0,
            validator: None,
        })
    }

    pub fn validator(&self) -> Option<&str> {
        self.validator.as_deref()
    }

    pub fn final_url(&self) -> &Url {
        self.response.url()
    }
    pub fn total(&self) -> Option<i64> {
        self.total
    }
    pub fn headers(&self) -> &header::HeaderMap {
        self.response.headers()
    }

    /// Pass an exclusively created, empty file. Await this future through drain
    /// before releasing the run or replacing its target.
    pub async fn save(self, run: Run, file: File) -> Result<TransferReport, TransferError> {
        let (_control, stop) = tokio::sync::oneshot::channel();
        self.save_controlled(run, file, stop, |_| {}).await
    }

    /// Stop is observed only between blocks. The callback receives confirmed
    /// absolute positions, and the final report always follows writer drain.
    pub async fn save_controlled(
        self,
        run: Run,
        file: File,
        stop: tokio::sync::oneshot::Receiver<()>,
        progress: impl FnMut(Position),
    ) -> Result<TransferReport, TransferError> {
        let mut map = SegmentPlanner::default()
            .plan(self.total, false, false)
            .map_err(|_| TransferError::InvalidResponse)?;
        if self.offset > 0 {
            map.acknowledge(0, self.offset)
                .map_err(|_| TransferError::InvalidResponse)?;
        }
        let mut writer = Writer::start(run, file, map);
        let result = self.copy(run, &mut writer, stop, progress).await;
        let mut drain = writer.drain().await?;
        let outcome = match drain.failure {
            Some(error) => Err(error.into()),
            None => result.and_then(|_| {
                drain
                    .segments
                    .finish()
                    .map_err(|_| TransferError::InvalidResponse)
            }),
        };
        Ok(TransferReport {
            run,
            segments: drain.segments,
            outcome,
        })
    }

    async fn copy(
        mut self,
        run: Run,
        writer: &mut Writer,
        mut stop: tokio::sync::oneshot::Receiver<()>,
        mut progress: impl FnMut(Position),
    ) -> Result<(), TransferError> {
        let mut pos = Position {
            run,
            sequence: 0,
            segment: 0,
            offset: self.offset,
        };
        loop {
            let chunk = tokio::select! {
                biased;
                _=&mut stop=>return Err(TransferError::Interrupted),
                chunk=timeout(IDLE,self.response.chunk())=>chunk.map_err(|_|TransferError::Timeout)??,
            };
            let Some(chunk) = chunk else { break };
            if self
                .total
                .is_some_and(|n| chunk.len() as i64 > n - pos.offset)
            {
                return Err(TransferError::InvalidResponse);
            }
            for data in chunk.chunks(MAX_BLOCK) {
                if !matches!(
                    stop.try_recv(),
                    Err(tokio::sync::oneshot::error::TryRecvError::Empty)
                ) {
                    return Err(TransferError::Interrupted);
                }
                pos.sequence += 1;
                let receipt = writer.enqueue(pos, data.into()).await?;
                pos = receipt.await.map_err(|_| WriteError::Stopped)??;
                progress(pos);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

//! Validate every representation before submitting its bytes to the writer.
use crate::metrics::Meter;
mod parallel;
pub(crate) use parallel::Prepared;
mod range;
pub mod routing;
use crate::limiter::Limiter;
use crate::{
    SegmentPlanner,
    writer::{MAX_BLOCK, Position, Run, WriteError, Writer},
};
use rainfall_domain::{RouteOverride, RouteTransport, SegmentMap};
pub use range::Resume;
use reqwest::{Client, Response, StatusCode, Url, header, redirect, retry};
use routing::{HopDecision, NetworkPolicy, ProxyMode};
use std::{
    fs::File,
    sync::{Arc, RwLock},
    time::Duration,
};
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
    #[error("missing segment suffixes")]
    Gaps(Vec<usize>),
    #[error("host rate limited")]
    Throttled(Duration),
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

impl TransferError {
    /// 诊断仅提取响应码，不暴露底层请求地址。
    pub(crate) fn status_code(&self) -> Option<u16> {
        match self {
            Self::Status(code) => Some(code.as_u16()),
            Self::Throttled(_) => Some(429),
            _ => None,
        }
    }

    pub(crate) fn transient(&self) -> bool {
        match self {
            Self::Incomplete | Self::Timeout | Self::Gaps(_) | Self::Throttled(_) => true,
            Self::Status(s) => matches!(s.as_u16(), 500 | 502 | 503 | 504),
            Self::Network(e) => {
                if e.is_body() || e.is_decode() {
                    return true;
                }
                let mut source = std::error::Error::source(e);
                while let Some(cause) = source {
                    if let Some(io) = cause.downcast_ref::<std::io::Error>() {
                        use std::io::ErrorKind::*;
                        if matches!(
                            io.kind(),
                            ConnectionRefused
                                | ConnectionAborted
                                | ConnectionReset
                                | TimedOut
                                | UnexpectedEof
                                | NotConnected
                                | HostUnreachable
                                | NetworkUnreachable
                                | BrokenPipe
                        ) || matches!(io.raw_os_error(), Some(11001..=11004))
                        {
                            return true;
                        }
                    }
                    source = cause.source();
                }
                false
            }
            _ => false,
        }
    }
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

struct Pool {
    policy: NetworkPolicy,
    /// 显式禁用系统与环境代理的直连连接池。
    direct: Client,
    /// 遵循当前网络策略（系统代理 / 手动 HTTP·SOCKS5 / 全局直连）的代理连接池。
    proxied: Client,
}

/// 复用直连与代理双连接池（ADR-031）；只有调度器有权发起新一轮尝试。
#[derive(Clone)]
pub struct HttpClient(
    Arc<RwLock<Pool>>,
    Arc<tokio::sync::Mutex<std::collections::HashMap<String, Host>>>,
    Limiter,
);

#[derive(Default, Clone)]
struct Host {
    gate: std::sync::Arc<tokio::sync::RwLock<()>>,
    until: Option<tokio::time::Instant>,
}

fn retry_after(response: &Response) -> Duration {
    let value = response
        .headers()
        .get(header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok());
    value
        .and_then(|s| {
            s.parse::<u64>().ok().map(Duration::from_secs).or_else(|| {
                httpdate::parse_http_date(s).ok().map(|d| {
                    d.duration_since(std::time::SystemTime::now())
                        .unwrap_or_default()
                })
            })
        })
        .unwrap_or(Duration::from_secs(1))
}

fn configure_builder(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    builder
        .user_agent(concat!("Rainfall/", env!("CARGO_PKG_VERSION")))
        .redirect(redirect::Policy::none())
        .retry(retry::never())
        .connect_timeout(CONNECT)
        .no_gzip()
        .no_brotli()
        .no_deflate()
        .no_zstd()
}

fn build_proxied_client(policy: &NetworkPolicy) -> Result<Client, TransferError> {
    match policy.proxy_mode {
        ProxyMode::Direct => Ok(configure_builder(Client::builder().no_proxy()).build()?),
        ProxyMode::System => Ok(configure_builder(Client::builder()).build()?),
        ProxyMode::Manual => {
            routing::validate_proxy_url(&policy.proxy_url)
                .map_err(|_| TransferError::InvalidUrl)?;
            let proxy = reqwest::Proxy::all(policy.proxy_url.trim())
                .map_err(|_| TransferError::InvalidUrl)?;
            Ok(configure_builder(Client::builder().no_proxy().proxy(proxy)).build()?)
        }
    }
}

impl HttpClient {
    pub(crate) fn limiter(&self) -> &Limiter {
        &self.2
    }

    pub fn new() -> Result<Self, TransferError> {
        Self::with_policy(NetworkPolicy::default())
    }

    pub fn with_policy(policy: NetworkPolicy) -> Result<Self, TransferError> {
        policy.validate().map_err(|_| TransferError::InvalidUrl)?;
        let direct = configure_builder(Client::builder().no_proxy()).build()?;
        let proxied = build_proxied_client(&policy)?;
        Ok(Self(
            Arc::new(RwLock::new(Pool {
                policy,
                direct,
                proxied,
            })),
            Default::default(),
            Limiter::default(),
        ))
    }

    /// 热更新网络分流与镜像策略；已发出的连接继续使用原有句柄，后续新请求立刻切换。
    pub fn set_network_policy(&self, policy: NetworkPolicy) -> Result<(), TransferError> {
        policy.validate().map_err(|_| TransferError::InvalidUrl)?;
        let proxied = build_proxied_client(&policy)?;
        if let Ok(mut guard) = self.0.write() {
            guard.policy = policy;
            guard.proxied = proxied;
        }
        Ok(())
    }

    pub fn network_policy(&self) -> NetworkPolicy {
        self.0
            .read()
            .map(|guard| guard.policy.clone())
            .unwrap_or_default()
    }

    #[cfg(test)]
    fn build(builder: reqwest::ClientBuilder) -> Result<Self, TransferError> {
        let client = configure_builder(builder).build()?;
        let policy = NetworkPolicy {
            proxy_mode: ProxyMode::Direct,
            ..NetworkPolicy::default()
        };
        Ok(Self(
            Arc::new(RwLock::new(Pool {
                policy,
                direct: client.clone(),
                proxied: client,
            })),
            Default::default(),
            Limiter::default(),
        ))
    }

    pub async fn open_full(&self, address: &str) -> Result<FullResponse, TransferError> {
        let (full, _) = self.open_full_routed(address, RouteOverride::Auto).await?;
        Ok(full)
    }

    pub(super) async fn open_full_routed(
        &self,
        address: &str,
        task_override: RouteOverride,
    ) -> Result<(FullResponse, HopDecision), TransferError> {
        let (response, hop) = self
            .request_routed(address, reqwest::Method::GET, None, task_override)
            .await?;
        if response.status() != StatusCode::OK {
            return Err(TransferError::Status(response.status()));
        }
        Ok((FullResponse::validate(response, self.2.clone())?, hop))
    }

    pub(super) async fn request_routed(
        &self,
        address: &str,
        method: reqwest::Method,
        range: Option<(&str, Option<&str>)>,
        task_override: RouteOverride,
    ) -> Result<(Response, HopDecision), TransferError> {
        let mut url = Url::parse(address).map_err(|_| TransferError::InvalidUrl)?;
        // 仅在发请求前极短持读锁复制策略与连接池句柄，绝不跨 `.await` 持锁。
        let (policy, direct, proxied) = {
            let guard = self.0.read().map_err(|_| TransferError::InvalidResponse)?;
            (
                guard.policy.clone(),
                guard.direct.clone(),
                guard.proxied.clone(),
            )
        };
        let mut previous = None;
        for _ in 0..=MAX_REDIRECTS {
            if !matches!(url.scheme(), "http" | "https")
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return Err(TransferError::InvalidUrl);
            }
            url.set_fragment(None);
            // 手动跟进的每一跳（含 302 跳转至独立 CDN）都独立执行分流裁决。
            let hop = policy.decide_hop(&url, task_override);
            let client = if matches!(hop.transport, RouteTransport::Direct) {
                &direct
            } else {
                &proxied
            };
            let mut request = client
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
            let host = url.host_str().ok_or(TransferError::InvalidUrl)?.to_owned();
            let host_policy = self.1.lock().await.entry(host.clone()).or_default().clone();
            let permit: Arc<dyn Send + Sync> = if host_policy.until.is_some() {
                Arc::new(host_policy.gate.write_owned().await)
            } else {
                Arc::new(host_policy.gate.read_owned().await)
            };
            if let Some(remaining) = self
                .1
                .lock()
                .await
                .get(&host)
                .and_then(|p| p.until)
                .and_then(|t| t.checked_duration_since(tokio::time::Instant::now()))
            {
                return Err(TransferError::Throttled(remaining));
            }
            let mut response = timeout(HEADERS, request.send())
                .await
                .map_err(|_| TransferError::Timeout)??;
            response.extensions_mut().insert(permit);
            if response.status() == StatusCode::TOO_MANY_REQUESTS {
                let delay = retry_after(&response);
                let until = tokio::time::Instant::now()
                    .checked_add(delay)
                    .ok_or(TransferError::InvalidResponse)?;
                let mut hosts = self.1.lock().await;
                let host_policy = hosts.entry(host).or_default();
                host_policy.until = Some(host_policy.until.map_or(until, |old| old.max(until)));
                return Err(TransferError::Throttled(delay));
            }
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
                _ => return Ok((response, hop)),
            }
        }
        Err(TransferError::TooManyRedirects)
    }
}

/// Headers have been checked before the caller reserves a new target.
pub struct FullResponse {
    final_url: Box<Url>,
    response: Response,
    limiter: Limiter,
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
    fn validate(response: Response, limiter: Limiter) -> Result<Self, TransferError> {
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
            final_url: Box::new(range::object_url(response.url(), headers)),
            response,
            limiter,
            total,
            offset: 0,
            validator: None,
        })
    }

    pub fn validator(&self) -> Option<&str> {
        self.validator.as_deref()
    }

    pub fn final_url(&self) -> &Url {
        &self.final_url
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
        self.save_metered(run, file, stop, progress, &Meter::new(run))
            .await
    }

    async fn save_metered(
        self,
        run: Run,
        file: File,
        stop: tokio::sync::oneshot::Receiver<()>,
        progress: impl FnMut(Position),
        meter: &Meter,
    ) -> Result<TransferReport, TransferError> {
        let mut map = SegmentPlanner::default()
            .plan(self.total, false, false)
            .map_err(|_| TransferError::InvalidResponse)?;
        if self.offset > 0 {
            map.acknowledge(0, self.offset)
                .map_err(|_| TransferError::InvalidResponse)?;
        }
        let mut writer = Writer::start(run, file, map);
        let result = self.copy(run, &mut writer, stop, progress, meter).await;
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
        meter: &Meter,
    ) -> Result<(), TransferError> {
        let _reader = meter.reader();
        meter.request();
        let mut pos = Position {
            run,
            sequence: 0,
            segment: 0,
            offset: self.offset,
        };
        loop {
            let network = meter.network.start();
            let chunk = tokio::select! {
                biased;
                _=&mut stop=>return Err(TransferError::Interrupted),
                chunk=timeout(IDLE,self.response.chunk())=>chunk.map_err(|_|TransferError::Timeout)??,
            };
            drop(network);
            let Some(chunk) = chunk else { break };
            if self
                .total
                .is_some_and(|n| chunk.len() as i64 > n - pos.offset)
            {
                return Err(TransferError::InvalidResponse);
            }
            let mut rest = &chunk[..];
            while !rest.is_empty() {
                let quota = meter.quota.start();
                let count = tokio::select! {
                    biased;
                    _=&mut stop=>return Err(TransferError::Interrupted),
                    n=self.limiter.grant(run.task_id,rest.len().min(MAX_BLOCK))=>n?,
                };
                drop(quota);
                let (data, tail) = rest.split_at(count);
                rest = tail;
                if !matches!(
                    stop.try_recv(),
                    Err(tokio::sync::oneshot::error::TryRecvError::Empty)
                ) {
                    return Err(TransferError::Interrupted);
                }
                pos.sequence += 1;
                let wait = meter.writer.start();
                let receipt = writer.enqueue(pos, data.into()).await?;
                pos = receipt.await.map_err(|_| WriteError::Stopped)??;
                drop(wait);
                meter.confirm(count as i64);
                progress(pos);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

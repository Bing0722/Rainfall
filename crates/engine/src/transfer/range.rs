use super::*;
use reqwest::{Method, header::*};

/// The caller must also check the destination identity before writing.
pub struct Resume<'a> {
    pub final_url: &'a str,
    pub offset: i64,
    pub total: i64,
    pub validator: &'a str,
}

fn single(headers: &HeaderMap, key: HeaderName) -> Option<&str> {
    let mut values = headers.get_all(key).iter();
    let first = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(first)
}

fn validator(headers: &HeaderMap) -> Option<&str> {
    if headers
        .get_all(CONTENT_ENCODING)
        .iter()
        .any(|v| !v.as_bytes().eq_ignore_ascii_case(b"identity"))
    {
        return None;
    }
    if headers.contains_key(ETAG) {
        let tag = single(headers, ETAG)?;
        let inner = tag.strip_prefix('"')?.strip_suffix('"')?;
        return inner
            .bytes()
            .all(|b| b == 33 || (35..=126).contains(&b))
            .then_some(tag);
    }
    let modified = single(headers, LAST_MODIFIED)?;
    let date = httpdate::parse_http_date(single(headers, DATE)?).ok()?;
    let age = date
        .duration_since(httpdate::parse_http_date(modified).ok()?)
        .ok()?;
    (age.as_secs() >= 60).then_some(modified)
}

fn range_total(response: &Response, start: i64, end: i64) -> Option<i64> {
    if response.status() != StatusCode::PARTIAL_CONTENT {
        return None;
    }
    let (unit, value) = single(response.headers(), CONTENT_RANGE)?.split_once(' ')?;
    let (span, total) = value.split_once('/')?;
    if !unit.eq_ignore_ascii_case("bytes")
        || span != format!("{start}-{end}")
        || !total.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let total: i64 = total.parse().ok()?;
    (total > end
        && response
            .content_length()
            .is_none_or(|n| n == (end - start + 1) as u64))
    .then_some(total)
}

impl HttpClient {
    async fn probe(&self, address: &str) -> Result<Option<(Url, i64, String)>, TransferError> {
        let _ = timeout(
            Duration::from_secs(3),
            self.request(address, Method::HEAD, None),
        )
        .await;
        let response = self
            .request(address, Method::GET, Some(("bytes=0-0", None)))
            .await?;
        match response.status().as_u16() {
            401 | 403 | 404 | 407 | 410 | 429 | 500..=599 => {
                return Err(TransferError::Status(response.status()));
            }
            _ => {}
        }
        Ok(range_total(&response, 0, 0)
            .zip(validator(response.headers()))
            .map(|(total, token)| (response.url().clone(), total, token.to_owned())))
    }

    pub async fn open_single(
        &self,
        address: &str,
        resume: Option<Resume<'_>>,
    ) -> Result<FullResponse, TransferError> {
        let proof = self.probe(address).await?;
        let Some(old) = resume else {
            let mut full = self.open_full(address).await?;
            if let Some((url, n, token)) = proof
                && full.final_url() == &url
                && full.total == Some(n)
                && validator(full.headers()) == Some(&token)
            {
                full.validator = Some(token);
            }
            return Ok(full);
        };
        let Some((url, n, token)) = proof else {
            return Err(TransferError::Restart);
        };
        if url.as_str() != old.final_url
            || old.total != n
            || old.validator != token
            || old.offset < 0
            || old.offset >= n
        {
            return Err(TransferError::Restart);
        }
        let bytes = format!("bytes={}-{}", old.offset, n - 1);
        let response = self
            .request(address, Method::GET, Some((&bytes, Some(&token))))
            .await?;
        match response.status() {
            StatusCode::RANGE_NOT_SATISFIABLE => {
                drop(response);
                self.probe(address).await?;
                return Err(TransferError::Restart);
            }
            StatusCode::OK => return Err(TransferError::Restart),
            StatusCode::PARTIAL_CONTENT => {}
            status => return Err(TransferError::Status(status)),
        }
        if response.url() != &url
            || range_total(&response, old.offset, n - 1) != Some(n)
            || validator(response.headers()) != Some(&token)
        {
            return Err(TransferError::Restart);
        }
        Ok(FullResponse {
            response,
            total: Some(n),
            offset: old.offset,
            validator: Some(token),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weak_etag_blocks_date_fallback() {
        let mut h = HeaderMap::new();
        h.insert(DATE, "Tue, 15 Nov 1994 08:12:31 GMT".parse().unwrap());
        h.insert(
            LAST_MODIFIED,
            "Tue, 15 Nov 1994 08:11:31 GMT".parse().unwrap(),
        );
        assert!(validator(&h).is_some());
        h.insert(ETAG, "W/\"a\"".parse().unwrap());
        assert_eq!(validator(&h), None);
        h.insert(ETAG, "\"a\"".parse().unwrap());
        assert_eq!(validator(&h), Some("\"a\""));
        h.insert(CONTENT_ENCODING, "gzip".parse().unwrap());
        assert_eq!(validator(&h), None);
    }
}

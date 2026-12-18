use super::*;
use reqwest::{Method, header::*};

/// The caller must also check the destination identity before writing.
pub struct Resume<'a> {
    pub final_url: &'a str,
    pub offset: i64,
    pub total: i64,
    pub validator: &'a str,
}

pub(super) struct Proof {
    pub url: Url,
    pub total: i64,
    pub token: String,
    pub headers: HeaderMap,
    pub hop: HopDecision,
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

pub(super) fn object_url(url: &Url, headers: &HeaderMap) -> Url {
    let mut identity = url.clone();
    if url.scheme() == "https"
        && url
            .host_str()
            .is_some_and(|host| host.ends_with(".cdn.hf.co"))
        && let Some(mut parts) = url.path_segments()
        && let (Some(bridge), Some(repo), Some(object), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        && bridge.starts_with("xet-bridge-")
        && !repo.is_empty()
        && object.len() == 64
        && object.bytes().all(|b| b.is_ascii_hexdigit())
        && validator(headers).is_some_and(|tag| tag == format!("\"{object}\""))
    {
        identity.set_query(None);
    }
    identity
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
    pub(super) async fn probe_routed(
        &self,
        address: &str,
        task_override: RouteOverride,
    ) -> Result<Option<Proof>, TransferError> {
        if let Ok(Err(e @ TransferError::Throttled(_))) = timeout(
            Duration::from_secs(3),
            self.request_routed(address, Method::HEAD, None, task_override),
        )
        .await
        {
            return Err(e);
        }
        let (response, hop) = self
            .request_routed(
                address,
                Method::GET,
                Some(("bytes=0-0", None)),
                task_override,
            )
            .await?;
        match response.status().as_u16() {
            401 | 403 | 404 | 407 | 410 | 429 | 500..=599 => {
                return Err(TransferError::Status(response.status()));
            }
            _ => {}
        }
        Ok(range_total(&response, 0, 0)
            .zip(validator(response.headers()))
            .map(|(total, token)| Proof {
                url: object_url(response.url(), response.headers()),
                total,
                token: token.to_owned(),
                headers: response.headers().clone(),
                hop,
            }))
    }

    pub async fn open_single(
        &self,
        address: &str,
        resume: Option<Resume<'_>>,
    ) -> Result<FullResponse, TransferError> {
        let proof = self.probe_routed(address, RouteOverride::Auto).await?;
        let (full, _) = self
            .single_with_proof_routed(address, resume, proof, RouteOverride::Auto)
            .await?;
        Ok(full)
    }

    pub(super) async fn single_with_proof_routed(
        &self,
        address: &str,
        resume: Option<Resume<'_>>,
        proof: Option<Proof>,
        task_override: RouteOverride,
    ) -> Result<(FullResponse, HopDecision), TransferError> {
        let Some(old) = resume else {
            let (mut full, hop) = self.open_full_routed(address, task_override).await?;
            if let Some(Proof {
                url,
                total: n,
                token,
                ..
            }) = proof
                && full.final_url() == &url
                && full.total == Some(n)
                && validator(full.headers()) == Some(&token)
            {
                full.validator = Some(token);
            }
            return Ok((full, hop));
        };
        let Some(Proof {
            url,
            total: n,
            token,
            ..
        }) = proof
        else {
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
        let (response, hop) = match self
            .range_request_routed(address, &url, &token, n, old.offset, n, task_override)
            .await
        {
            Err(TransferError::Status(StatusCode::RANGE_NOT_SATISFIABLE)) => {
                self.probe_routed(address, task_override).await?;
                return Err(TransferError::Restart);
            }
            result => result?,
        };
        Ok((
            FullResponse {
                final_url: Box::new(url),
                response,
                limiter: self.2.clone(),
                total: Some(n),
                offset: old.offset,
                validator: Some(token),
            },
            hop,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) async fn range_request_routed(
        &self,
        address: &str,
        url: &Url,
        token: &str,
        n: i64,
        start: i64,
        end: i64,
        task_override: RouteOverride,
    ) -> Result<(Response, HopDecision), TransferError> {
        let bytes = format!("bytes={start}-{}", end - 1);
        let (response, hop) = self
            .request_routed(
                address,
                Method::GET,
                Some((&bytes, Some(token))),
                task_override,
            )
            .await?;
        match response.status() {
            StatusCode::OK => return Err(TransferError::Restart),
            StatusCode::PARTIAL_CONTENT => {}
            status => return Err(TransferError::Status(status)),
        }
        if &object_url(response.url(), response.headers()) != url
            || range_total(&response, start, end - 1) != Some(n)
            || validator(response.headers()) != Some(token)
        {
            return Err(TransferError::Restart);
        }
        Ok((response, hop))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_content_addressed_xet_objects_ignore_temporary_queries() {
        let key = "a".repeat(64);
        let mut headers = HeaderMap::new();
        headers.insert(ETAG, format!("\"{key}\"").parse().unwrap());
        let url = Url::parse(&format!(
            "https://us.aws.cdn.hf.co/xet-bridge-us/repo/{key}?Signature=first"
        ))
        .unwrap();
        let mut renewed = url.clone();
        renewed.set_query(Some("Signature=second"));
        assert_eq!(object_url(&url, &headers), object_url(&renewed, &headers));
        assert!(object_url(&url, &headers).query().is_none());
        renewed.set_host(Some("other.cdn.hf.co")).unwrap();
        assert_ne!(object_url(&url, &headers), object_url(&renewed, &headers));
        renewed.set_host(Some("notcdn.hf.co")).unwrap();
        assert_eq!(object_url(&renewed, &headers), renewed);
        for tag in [format!("W/\"{key}\""), "\"different\"".into()] {
            headers.insert(ETAG, tag.parse().unwrap());
            assert_eq!(object_url(&url, &headers), url);
        }
    }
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

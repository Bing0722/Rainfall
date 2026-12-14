use semver::Version;
use std::time::Duration;
use tokio::sync::watch;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Release {
    #[default]
    Idle,
    Checking,
    Current,
    Available {
        version: String,
        url: String,
    },
    Unavailable,
    Failed,
    Invalid,
}

pub fn valid_repository(input: &str) -> bool {
    repository(input).is_some()
}
fn repository(input: &str) -> Option<&str> {
    let path = input
        .trim()
        .strip_prefix("https://github.com/")?
        .trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    let valid = |v: &str| {
        !matches!(v, "" | "." | "..")
            && v.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    (valid(owner) && valid(name)).then_some(path)
}

fn compare(path: &str, body: &[u8], current: &str) -> Option<Release> {
    #[derive(serde::Deserialize)]
    struct Response {
        tag_name: String,
        prerelease: bool,
        draft: bool,
    }
    let r: Response = serde_json::from_slice(body).ok()?;
    if r.draft || r.prerelease {
        return None;
    }
    compare_tag(path, &r.tag_name, current)
}
fn compare_tag(path: &str, tag: &str, current: &str) -> Option<Release> {
    let tag = tag.strip_prefix('v').unwrap_or(tag);
    let v = Version::parse(tag).ok()?;
    if !v.pre.is_empty() {
        return None;
    }
    Some(
        if v.cmp_precedence(&Version::parse(current).ok()?).is_gt() {
            Release::Available {
                version: v.to_string(),
                url: format!("https://github.com/{path}/releases/latest"),
            }
        } else {
            Release::Current
        },
    )
}

async fn fetch(path: &str) -> Option<Release> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("Rainfall/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(10))
        .retry(reqwest::retry::never())
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?;
    let response = client
        .get(format!(
            "https://api.github.com/repos/{path}/releases/latest"
        ))
        .header("Accept-Encoding", "identity")
        .send()
        .await
        .ok()?;
    if response.status() == reqwest::StatusCode::FORBIDDEN
        && response
            .headers()
            .get("x-ratelimit-remaining")
            .is_some_and(|v| v == "0")
    {
        let page = client
            .head(format!("https://github.com/{path}/releases/latest"))
            .send()
            .await
            .ok()?;
        if !page.status().is_redirection() {
            return None;
        }
        let location = page
            .headers()
            .get(reqwest::header::LOCATION)?
            .to_str()
            .ok()?;
        return from_location(path, location);
    }
    decode(path, response).await
}
fn from_location(path: &str, location: &str) -> Option<Release> {
    let tag = location.strip_prefix(&format!("https://github.com/{path}/releases/tag/"))?;
    compare_tag(path, tag, env!("CARGO_PKG_VERSION"))
}
async fn decode(path: &str, mut response: reqwest::Response) -> Option<Release> {
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Some(Release::Unavailable);
    }
    if !response.status().is_success() {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if body.len() + chunk.len() > 1024 * 1024 {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    compare(path, &body, env!("CARGO_PKG_VERSION"))
}

/// Replacing the requested source cancels the previous lookup, including on clear.
#[derive(Clone)]
pub(crate) struct Releases {
    request: watch::Sender<String>,
    result: watch::Receiver<Release>,
}
impl Releases {
    pub fn channel() -> (Self, impl Future<Output = ()> + Send + 'static) {
        let (request, mut rx) = watch::channel(String::new());
        let (tx, result) = watch::channel(Release::Idle);
        (Self { request, result }, async move {
            while rx.changed().await.is_ok() {
                let source = rx.borrow_and_update().clone();
                let Some(path) = repository(&source) else {
                    tx.send_replace(if source.is_empty() {
                        Release::Idle
                    } else {
                        Release::Invalid
                    });
                    continue;
                };
                tx.send_replace(Release::Checking);
                tokio::select! {
                    biased;
                    change=rx.changed()=>{if change.is_err(){break}rx.mark_changed();}
                    status=fetch(path)=>{tx.send_replace(status.unwrap_or(Release::Failed));}
                }
            }
        })
    }
    pub fn check(&self, address: String) {
        self.request.send_replace(address);
    }
}
impl super::Controller {
    pub fn release(&self) -> Release {
        self.releases.result.borrow().clone()
    }
    pub fn check_updates(&self, address: &str) -> bool {
        let address = address.trim();
        if !address.is_empty() && repository(address).is_none() {
            return false;
        }
        self.configure(|p| p.repository = address.to_owned());
        self.releases.check(address.to_owned());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "requires GitHub API access"]
    async fn public_github_release() {
        assert!(matches!(
            fetch("cli/cli").await,
            Some(Release::Available { .. } | Release::Current)
        ));
    }

    #[tokio::test]
    async fn missing_release_is_distinct_from_network_failure() {
        use std::io::{Read, Write};
        for (status, expected) in [(404, Some(Release::Unavailable)), (503, None)] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let worker = std::thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                let mut buf = [0; 2048];
                assert!(socket.read(&mut buf).unwrap() > 0);
                write!(
                    socket,
                    "HTTP/1.1 {status} Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
            });
            let response = reqwest::Client::builder()
                .no_proxy()
                .build()
                .unwrap()
                .get(format!("http://{addr}"))
                .send()
                .await
                .unwrap();
            assert_eq!(decode("a/b", response).await, expected);
            worker.join().unwrap();
        }
    }
    #[test]
    fn accepts_only_public_github_paths() {
        assert_eq!(
            repository("https://github.com/example/Rainfall.git/"),
            Some("example/Rainfall")
        );
        for suffix in [
            "../a",
            "foo/..",
            "a/b?token=x",
            "a/b#main",
            "a/b/c",
            "a/",
            "/b",
            "a/%2F",
        ] {
            assert!(repository(&format!("https://github.com/{suffix}")).is_none());
        }
        assert!(repository("https://github.com.example/foo/bar").is_none());
    }
    #[test]
    fn release_redirect_must_belong_to_source() {
        assert!(from_location("a/b", "https://github.com/a/b/releases/tag/v1.0.0").is_some());
        assert!(from_location("a/b", "https://github.com/a/c/releases/tag/v1.0.0").is_none());
        assert!(from_location("a/b", "https://github.com/a/b/releases/tag/v1.0.0-beta").is_none());
    }
    #[test]
    fn compares_stable_tags_numerically() {
        let body = br#"{"tag_name":"v1.10.0","prerelease":false,"draft":false}"#;
        assert!(matches!(
            compare("a/b", body, "1.9.9"),
            Some(Release::Available { .. })
        ));
        assert_eq!(compare("a/b", body, "1.10.0+build"), Some(Release::Current));
        assert_eq!(compare("a/b", body, "2.0.0"), Some(Release::Current));
        assert_eq!(
            compare(
                "a/b",
                br#"{"tag_name":"v2.0.0-beta.1","prerelease":true,"draft":false}"#,
                "1.0.0"
            ),
            None
        );
        assert_eq!(compare("a/b", b"{}", "1.0.0"), None);
    }
}

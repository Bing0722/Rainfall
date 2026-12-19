//! GitHub 正式发布版本检查、校验下载与自更新状态机（ADR-027 / ADR-029 / ADR-032）。
//!
//! - 固定官方仓库来源，不信任旧配置或第三方镜像分发程序二进制；
//! - 网络请求复用当前 `NetworkPolicy` 的系统/手动代理配置；
//! - 下载流按块回报进度，校验 SHA-256 后经 [`crate::updater`] 解压暂存 `Rainfall.exe`。

use crate::{
    settings::Settings,
    updater::{
        PendingInstall, UpdateFailure, extract_verified_exe_from_zip,
        is_official_release_download_url, parse_asset_digest, parse_release_digests,
        stage_verified_exe,
    },
};
use rainfall_engine::transfer::routing::{NetworkPolicy, ProxyMode, validate_proxy_url};
use semver::Version;
use std::{
    fs::{self, File},
    io::Write,
    path::PathBuf,
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, watch};

/// 更新检查与下载共用固定官方来源，旧配置不能改写请求目标。
pub const REPOSITORY: &str = "https://github.com/Bing0722/Rainfall";

/// 新版本的完整元数据与可校验资产信息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub title: String,
    pub notes: String,
    pub page_url: String,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub asset_size: Option<u64>,
    pub zip_sha256: Option<String>,
    pub exe_sha256: Option<String>,
}

impl ReleaseInfo {
    /// 仅当资产来自 GitHub 官方发布域且具备至少一个发布者 SHA-256 摘要时，才允许应用内自动下载安装。
    pub fn can_auto_install(&self) -> bool {
        let repo_path = REPOSITORY.trim_start_matches("https://github.com/");
        self.download_url
            .as_deref()
            .is_some_and(|url| is_official_release_download_url(url, repo_path))
            && (self.zip_sha256.is_some() || self.exe_sha256.is_some())
    }
}

/// 更新检查、下载、校验与安装准备的全生命周期状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Release {
    #[default]
    Idle,
    Checking,
    Current,
    Available(ReleaseInfo),
    Downloading {
        info: ReleaseInfo,
        downloaded: u64,
        total: Option<u64>,
    },
    Verifying(ReleaseInfo),
    Ready {
        info: ReleaseInfo,
        staged_exe: PathBuf,
    },
    UpdateError {
        info: ReleaseInfo,
        reason: UpdateFailure,
    },
    Unavailable,
    Failed,
}

impl Release {
    pub fn info(&self) -> Option<&ReleaseInfo> {
        match self {
            Self::Available(info)
            | Self::Downloading { info, .. }
            | Self::Verifying(info)
            | Self::Ready { info, .. }
            | Self::UpdateError { info, .. } => Some(info),
            _ => None,
        }
    }

    pub fn is_downloading(&self) -> bool {
        matches!(self, Self::Downloading { .. } | Self::Verifying(_))
    }
}

#[derive(serde::Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    digest: Option<String>,
}

#[derive(serde::Deserialize)]
struct ReleaseResponse {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: Option<String>,
    prerelease: bool,
    draft: bool,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

fn select_windows_asset(assets: &[ReleaseAsset]) -> Option<&ReleaseAsset> {
    let score = |asset: &ReleaseAsset| -> Option<u8> {
        let lower = asset.name.to_ascii_lowercase();
        if lower.ends_with(".zip") && lower.contains("windows-x64") {
            Some(3)
        } else if lower.ends_with(".zip") && lower.contains("rainfall") {
            Some(2)
        } else if lower.ends_with(".exe") && lower.contains("windows-x64") {
            Some(1)
        } else {
            None
        }
    };
    assets
        .iter()
        .filter_map(|a| score(a).map(|s| (s, a)))
        .max_by_key(|(s, _)| *s)
        .map(|(_, a)| a)
}

fn compare(path: &str, body: &[u8], current: &str) -> Option<Release> {
    let r: ReleaseResponse = serde_json::from_slice(body).ok()?;
    if r.draft || r.prerelease {
        return None;
    }
    let tag = r.tag_name.strip_prefix('v').unwrap_or(&r.tag_name);
    let version = Version::parse(tag).ok()?;
    if !version.pre.is_empty() {
        return None;
    }
    let current_ver = Version::parse(current).ok()?;
    if !version.cmp_precedence(&current_ver).is_gt() {
        return Some(Release::Current);
    }

    let notes = r.body.unwrap_or_default().trim().to_owned();
    let (note_zip_sha, note_exe_sha) = parse_release_digests(&notes);
    let selected = select_windows_asset(&r.assets);
    let asset_digest = selected.and_then(|a| parse_asset_digest(a.digest.as_deref()));
    let is_exe_asset = selected.is_some_and(|a| a.name.to_ascii_lowercase().ends_with(".exe"));
    let zip_sha256 = if is_exe_asset {
        None
    } else {
        asset_digest.clone().or(note_zip_sha)
    };
    let exe_sha256 = if is_exe_asset {
        asset_digest.or(note_exe_sha)
    } else {
        note_exe_sha
    };
    let page_url = r
        .html_url
        .filter(|u| u.starts_with(&format!("https://github.com/{path}/releases/")))
        .unwrap_or_else(|| format!("https://github.com/{path}/releases/latest"));

    Some(Release::Available(ReleaseInfo {
        version: version.to_string(),
        title: r
            .name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("Rainfall v{version}")),
        notes,
        page_url,
        asset_name: selected.map(|a| a.name.clone()),
        download_url: selected.map(|a| a.browser_download_url.clone()),
        asset_size: selected.and_then(|a| a.size),
        zip_sha256,
        exe_sha256,
    }))
}

fn compare_tag(path: &str, tag: &str, current: &str) -> Option<Release> {
    let tag = tag.strip_prefix('v').unwrap_or(tag);
    let v = Version::parse(tag).ok()?;
    if !v.pre.is_empty() {
        return None;
    }
    Some(
        if v.cmp_precedence(&Version::parse(current).ok()?).is_gt() {
            Release::Available(ReleaseInfo {
                version: v.to_string(),
                title: format!("Rainfall v{v}"),
                notes: String::new(),
                page_url: format!("https://github.com/{path}/releases/latest"),
                asset_name: None,
                download_url: None,
                asset_size: None,
                zip_sha256: None,
                exe_sha256: None,
            })
        } else {
            Release::Current
        },
    )
}

fn build_release_client(policy: &NetworkPolicy, timeout: Duration) -> Option<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .user_agent(concat!("Rainfall/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .timeout(timeout)
        .retry(reqwest::retry::never())
        .redirect(reqwest::redirect::Policy::none());
    match policy.proxy_mode {
        ProxyMode::Direct => {
            builder = builder.no_proxy();
        }
        ProxyMode::Manual if validate_proxy_url(policy.proxy_url.trim()).is_ok() => {
            let proxy = reqwest::Proxy::all(policy.proxy_url.trim()).ok()?;
            builder = builder.proxy(proxy);
        }
        ProxyMode::System | ProxyMode::Manual => {}
    }
    builder.build().ok()
}

async fn fetch(path: &str, policy: &NetworkPolicy) -> Option<Release> {
    let client = build_release_client(policy, Duration::from_secs(12))?;
    let response = client
        .get(format!(
            "https://api.github.com/repos/{path}/releases/latest"
        ))
        .header("Accept", "application/vnd.github+json")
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

async fn download_and_verify(
    repo_path: &str,
    info: ReleaseInfo,
    policy: NetworkPolicy,
    updates_dir: PathBuf,
    tx: watch::Sender<Release>,
) -> Result<PathBuf, UpdateFailure> {
    if info.zip_sha256.is_none() && info.exe_sha256.is_none() {
        return Err(UpdateFailure::MissingDigest);
    }
    let mut current_url = info
        .download_url
        .clone()
        .ok_or(UpdateFailure::UntrustedSource)?;
    if !is_official_release_download_url(&current_url, repo_path) {
        return Err(UpdateFailure::UntrustedSource);
    }
    let client =
        build_release_client(&policy, Duration::from_secs(300)).ok_or(UpdateFailure::Network)?;

    // 手动跟随 GitHub Release 重定向（最多 5 跳），每一跳都强制校验官方域名。
    let mut response = None;
    for _ in 0..=5 {
        let resp = client
            .get(&current_url)
            .header("Accept-Encoding", "identity")
            .send()
            .await
            .map_err(|_| UpdateFailure::Network)?;
        if resp.status().is_redirection() {
            let loc = resp
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or(UpdateFailure::UntrustedSource)?;
            let next_url = reqwest::Url::parse(&current_url)
                .and_then(|base| base.join(loc))
                .map_err(|_| UpdateFailure::UntrustedSource)?
                .to_string();
            if !is_official_release_download_url(&next_url, repo_path) {
                return Err(UpdateFailure::UntrustedSource);
            }
            current_url = next_url;
            continue;
        }
        if !resp.status().is_success() {
            return Err(UpdateFailure::Network);
        }
        response = Some(resp);
        break;
    }
    let mut resp = response.ok_or(UpdateFailure::Network)?;
    let total = resp.content_length().or(info.asset_size);

    fs::create_dir_all(&updates_dir).map_err(|_| UpdateFailure::DiskWrite)?;
    let part_path = updates_dir.join(format!("Rainfall-v{}.pkg.part", info.version));
    let _ = fs::remove_file(&part_path);
    let mut file = File::create_new(&part_path).map_err(|_| UpdateFailure::DiskWrite)?;

    let mut downloaded = 0u64;
    let mut last_emit = Instant::now();
    tx.send_replace(Release::Downloading {
        info: info.clone(),
        downloaded: 0,
        total,
    });

    while let Some(chunk) = resp.chunk().await.map_err(|_| {
        let _ = fs::remove_file(&part_path);
        UpdateFailure::Network
    })? {
        if file.write_all(&chunk).is_err() {
            drop(file);
            let _ = fs::remove_file(&part_path);
            return Err(UpdateFailure::DiskWrite);
        }
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        if last_emit.elapsed() >= Duration::from_millis(120) {
            last_emit = Instant::now();
            tx.send_replace(Release::Downloading {
                info: info.clone(),
                downloaded,
                total,
            });
        }
    }
    if file.sync_all().is_err() {
        drop(file);
        let _ = fs::remove_file(&part_path);
        return Err(UpdateFailure::DiskWrite);
    }
    drop(file);

    tx.send_replace(Release::Verifying(info.clone()));
    let staged_dir = updates_dir.join(format!("staged-v{}", info.version));
    let staged_exe = staged_dir.join("Rainfall.exe");
    let is_exe = info
        .asset_name
        .as_deref()
        .is_some_and(|n| n.to_ascii_lowercase().ends_with(".exe"));
    let zip_sha = info.zip_sha256.clone();
    let exe_sha = info.exe_sha256.clone();
    let part_for_verify = part_path.clone();
    let staged_for_verify = staged_exe.clone();

    let verify_result = tokio::task::spawn_blocking(move || {
        let res = if is_exe {
            stage_verified_exe(&part_for_verify, &staged_for_verify, exe_sha.as_deref())
        } else {
            extract_verified_exe_from_zip(
                &part_for_verify,
                &staged_for_verify,
                zip_sha.as_deref(),
                exe_sha.as_deref(),
            )
        };
        let _ = fs::remove_file(&part_for_verify);
        res
    })
    .await
    .map_err(|_| UpdateFailure::InvalidPackage)?;

    verify_result?;
    Ok(staged_exe)
}

enum ReleaseCmd {
    Check,
    Download,
    CancelDownload,
}

/// 异步更新协调器：串行处理版本检查、手动或自动下载校验，并允许随时取消下载。
#[derive(Clone)]
pub(crate) struct Releases {
    commands: mpsc::UnboundedSender<ReleaseCmd>,
    result: watch::Receiver<Release>,
    updates_dir: PathBuf,
}

impl Releases {
    pub fn channel(
        settings: Settings,
        updates_dir: PathBuf,
    ) -> (Self, impl Future<Output = ()> + Send + 'static) {
        let (commands, mut cmd_rx) = mpsc::unbounded_channel();
        let (tx, result) = watch::channel(Release::Idle);
        let worker_dir = updates_dir.clone();
        let worker = async move {
            let repo_path = REPOSITORY.trim_start_matches("https://github.com/");
            let mut active_download: Option<(
                ReleaseInfo,
                tokio::task::JoinHandle<Result<PathBuf, UpdateFailure>>,
            )> = None;

            loop {
                tokio::select! {
                    biased;
                    cmd = cmd_rx.recv() => {
                        let Some(cmd) = cmd else {
                            if let Some((_, handle)) = active_download.take() {
                                handle.abort();
                            }
                            break;
                        };
                        match cmd {
                            ReleaseCmd::Check => {
                                if active_download.is_some() {
                                    continue;
                                }
                                tx.send_replace(Release::Checking);
                                let policy = settings.snapshot().network;
                                let status = fetch(repo_path, &policy).await.unwrap_or(Release::Failed);
                                if matches!(status,Release::Failed) {
                                    tracing::warn!(name:"update_check_failed",target:"app.updater", "");
                                } else {
                                    tracing::info!(name:"update_checked",target:"app.updater", "");
                                }
                                let auto_dl = settings.snapshot().auto_download_update;
                                if let Release::Available(ref info) = status
                                    && auto_dl
                                    && info.can_auto_install()
                                {
                                    let info_clone = info.clone();
                                    tx.send_replace(status);
                                    let handle = tokio::spawn(download_and_verify(
                                        repo_path,
                                        info_clone.clone(),
                                        policy,
                                        worker_dir.clone(),
                                        tx.clone(),
                                    ));
                                    active_download = Some((info_clone, handle));
                                } else {
                                    tx.send_replace(status);
                                }
                            }
                            ReleaseCmd::Download => {
                                if active_download.is_some() {
                                    continue;
                                }
                                let current = tx.borrow().clone();
                                let info_opt = match current {
                                    Release::Available(info) | Release::UpdateError { info, .. } => {
                                        Some(info)
                                    }
                                    _ => None,
                                };
                                if let Some(info) = info_opt {
                                    let policy = settings.snapshot().network;
                                    let handle = tokio::spawn(download_and_verify(
                                        repo_path,
                                        info.clone(),
                                        policy,
                                        worker_dir.clone(),
                                        tx.clone(),
                                    ));
                                    active_download = Some((info, handle));
                                }
                            }
                            ReleaseCmd::CancelDownload => {
                                if let Some((info, handle)) = active_download.take() {
                                    handle.abort();
                                    let part = worker_dir.join(format!("Rainfall-v{}.pkg.part", info.version));
                                    let _ = fs::remove_file(part);
                                    tx.send_replace(Release::Available(info));
                                }
                            }
                        }
                    }
                    done = async {
                        if let Some((_, handle)) = &mut active_download {
                            Some(handle.await)
                        } else {
                            std::future::pending().await
                        }
                    } => {
                        if let Some(join_res) = done
                            && let Some((info, _)) = active_download.take()
                        {
                            match join_res {
                                Ok(Ok(staged_exe)) => {
                                    tracing::info!(name:"update_ready",target:"app.updater", "");
                                    tx.send_replace(Release::Ready { info, staged_exe });
                                }
                                Ok(Err(reason)) => {
                                    tracing::warn!(name:"update_download_failed",target:"app.updater", "");
                                    tx.send_replace(Release::UpdateError { info, reason });
                                }
                                Err(_) => {
                                    tx.send_replace(Release::Available(info));
                                }
                            }
                        }
                    }
                }
            }
        };

        (
            Self {
                commands,
                result,
                updates_dir,
            },
            worker,
        )
    }

    pub fn check(&self) {
        let _ = self.commands.send(ReleaseCmd::Check);
    }

    pub fn download(&self) {
        let _ = self.commands.send(ReleaseCmd::Download);
    }

    pub fn cancel_download(&self) {
        let _ = self.commands.send(ReleaseCmd::CancelDownload);
    }

    pub fn updates_dir(&self) -> &PathBuf {
        &self.updates_dir
    }
}

impl super::Controller {
    pub fn release(&self) -> Release {
        self.releases.result.borrow().clone()
    }
    pub fn check_updates(&self) {
        self.releases.check();
    }
    pub fn download_update(&self) {
        self.releases.download();
    }
    pub fn cancel_update_download(&self) {
        self.releases.cancel_download();
    }
    /// 切换「发现新版后自动下载」；若当前已有可安装的新版本且刚开启该项，立即开始后台下载。
    pub fn set_auto_download_update(&self, enabled: bool) {
        self.configure(|p| p.auto_download_update = enabled);
        if enabled
            && let Release::Available(info) = self.release()
            && info.can_auto_install()
        {
            self.download_update();
        }
    }
    /// 准备在主进程安全退出并释放单实例锁后执行自动替换与重启安装（ADR-032）。
    pub fn prepare_install_update(&self) -> Result<(), UpdateFailure> {
        let Release::Ready { info, staged_exe } = self.release() else {
            return Err(UpdateFailure::InvalidPackage);
        };
        let pending = PendingInstall::prepare(
            info.version,
            staged_exe,
            self.releases.updates_dir().clone(),
        )?;
        *self.pending_install.lock().unwrap() = Some(pending);
        Ok(())
    }
    /// 由 `main()` 在 `session.shutdown()` 且释放单实例锁后调用，真正拉起外部更新接力进程。
    pub fn apply_pending_update(&self) -> std::io::Result<bool> {
        let pending = self.pending_install.lock().unwrap().take();
        let Some(pending) = pending else {
            return Ok(false);
        };
        crate::updater::launch_pending_update(&pending)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "requires GitHub API access"]
    async fn public_github_release() {
        assert!(matches!(
            fetch("cli/cli", &NetworkPolicy::default()).await,
            Some(Release::Available(_) | Release::Current)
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
    fn legacy_settings_cannot_override_release_source() {
        let prefs: crate::Preferences = serde_json::from_str(
            r#"{"repository":"https://github.com/other/project","automatic":false}"#,
        )
        .unwrap();
        assert!(!prefs.automatic);
        assert!(!prefs.auto_download_update);
        assert!(
            serde_json::to_value(prefs)
                .unwrap()
                .get("repository")
                .is_none()
        );
        assert_eq!(REPOSITORY, "https://github.com/Bing0722/Rainfall");
    }
    #[test]
    fn release_redirect_must_belong_to_source() {
        assert!(from_location("a/b", "https://github.com/a/b/releases/tag/v1.0.0").is_some());
        assert!(from_location("a/b", "https://github.com/a/c/releases/tag/v1.0.0").is_none());
        assert!(from_location("a/b", "https://github.com/a/b/releases/tag/v1.0.0-beta").is_none());
    }
    #[test]
    fn compares_stable_tags_and_parses_release_notes_and_digests() {
        let zip_hash = "a".repeat(64);
        let exe_hash = "b".repeat(64);
        let body = format!(
            r#"{{
                "tag_name":"v1.10.0",
                "name":"Rainfall Lite v1.10.0",
                "body":"修复若干问题\n\n- ZIP SHA-256: {zip_hash}\n- Rainfall.exe SHA-256: {exe_hash}",
                "html_url":"https://github.com/Bing0722/Rainfall/releases/tag/v1.10.0",
                "prerelease":false,
                "draft":false,
                "assets":[{{
                    "name":"Rainfall-v1.10.0-windows-x64-lite.zip",
                    "browser_download_url":"https://github.com/Bing0722/Rainfall/releases/download/v1.10.0/Rainfall-v1.10.0-windows-x64-lite.zip",
                    "size":12345678
                }}]
            }}"#
        );
        let parsed = compare("Bing0722/Rainfall", body.as_bytes(), "1.9.9").unwrap();
        let Release::Available(info) = parsed else {
            panic!("expected Available");
        };
        assert_eq!(info.version, "1.10.0");
        assert_eq!(info.title, "Rainfall Lite v1.10.0");
        assert!(info.notes.contains("修复若干问题"));
        assert_eq!(info.asset_size, Some(12_345_678));
        assert_eq!(info.zip_sha256.as_deref(), Some(zip_hash.as_str()));
        assert_eq!(info.exe_sha256.as_deref(), Some(exe_hash.as_str()));
        assert!(info.can_auto_install());

        assert_eq!(
            compare("Bing0722/Rainfall", body.as_bytes(), "1.10.0+build"),
            Some(Release::Current)
        );
        assert_eq!(
            compare("Bing0722/Rainfall", body.as_bytes(), "2.0.0"),
            Some(Release::Current)
        );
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

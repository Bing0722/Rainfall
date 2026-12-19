use rainfall_engine::transfer::routing::NetworkPolicy;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
};
use tokio::sync::watch;

pub const RATES: [i64; 6] = [0, 1_000_000, 2_000_000, 5_000_000, 10_000_000, 20_000_000];
pub const REFRESH_INTERVALS: [u16; 3] = [500, 1000, 2000];

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    version: u32,
    pub theme: usize,
    /// 窗口与卡片材质：0 纯色、1 云母、2 深云母、3 亚克力、4 液态玻璃。
    pub backdrop: usize,
    pub palette: Option<String>,
    pub font_size: u8,
    pub scale: u8,
    pub refresh_ms: u16,
    pub density: usize,
    /// 下载列表视图模式：0 表格（默认）、1 双行任务卡片。
    pub list_style: usize,
    pub overview: usize,
    /// 应用内 Toast 通知位置：0 左上、1 顶部居中、2 右上（默认）、3 左下、4 底部居中、5 右下。
    pub toast_placement: usize,
    pub parallel: usize,
    pub connections: u8,
    pub retries: u8,
    pub rate: i64,
    pub keep: bool,
    pub automatic: bool,
    /// 发现新版本后自动在后台下载并校验安装包；关闭时仅提示，需用户手动点击下载（ADR-032）。
    pub auto_download_update: bool,
    /// 前台自动识别剪贴板中的 HTTP/HTTPS 下载链接并弹出确认框（ADR-032）。
    #[serde(default = "default_true")]
    pub clipboard_monitor: bool,
    pub completion: usize,
    pub classify: bool,
    pub directory: Option<String>,
    /// 代理模式、域名分流与镜像重写策略（ADR-031；严禁内嵌代理密码）。
    pub network: NetworkPolicy,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            version: 1,
            theme: 0,
            backdrop: 0,
            palette: None,
            font_size: 13,
            scale: 100,
            refresh_ms: 1000,
            density: 0,
            list_style: 0,
            overview: 0,
            toast_placement: 2,
            parallel: 3,
            connections: 4,
            retries: 5,
            rate: 0,
            keep: true,
            automatic: true,
            auto_download_update: false,
            clipboard_monitor: true,
            completion: 0,
            classify: true,
            directory: None,
            network: NetworkPolicy::default(),
        }
    }
}
impl Preferences {
    fn load(path: &Path) -> io::Result<Self> {
        let bytes = match fs::read(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            result => result?,
        };
        let value: serde_json::Value = serde_json::from_slice(&bytes)?;
        if value.get("version").and_then(|v| v.as_u64()) != Some(1) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let p: Self = serde_json::from_value(value)?;
        if p.directory
            .as_deref()
            .is_some_and(|d| !Path::new(d).is_absolute())
            || p.completion > 2
            || p.theme > 3
            || p.backdrop > 4
            || p.palette.as_deref().is_some_and(|c| c.len() > 64)
            || !(11..=20).contains(&p.font_size)
            || !(80..=150).contains(&p.scale)
            || !REFRESH_INTERVALS.contains(&p.refresh_ms)
            || p.density > 2
            || p.list_style > 1
            || p.overview > 2
            || p.toast_placement > 5
            || !(1..=10).contains(&p.parallel)
            || !(1..=6).contains(&p.connections)
            || p.retries > 5
            || !RATES.contains(&p.rate)
            || p.network.validate().is_err()
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(p)
    }
    fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?
        }
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&temp)?;
        let result = (|| {
            file.write_all(&serde_json::to_vec_pretty(self)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }
}

/// Only the latest snapshot is needed. One writer serializes replacements.
#[derive(Clone)]
pub(crate) struct Settings {
    latest: Arc<Mutex<Preferences>>,
    wake: mpsc::SyncSender<bool>,
    failed: watch::Sender<bool>,
}
impl Settings {
    pub fn open(directory: Option<PathBuf>) -> (Self, std::thread::JoinHandle<()>) {
        let path = directory.map(|d| d.join("settings.json"));
        let loaded = path.as_deref().map(Preferences::load).transpose();
        let failed = watch::Sender::new(loaded.is_err());
        let writable = loaded.is_ok();
        if !writable {
            tracing::warn!(name:"settings_read_failed",target:"app.settings", "");
        }
        let latest = Arc::new(Mutex::new(loaded.ok().flatten().unwrap_or_default()));
        let (wake, rx) = mpsc::sync_channel(1);
        let settings = Self {
            latest: latest.clone(),
            wake,
            failed: failed.clone(),
        };
        let writer = std::thread::spawn(move || {
            while let Ok(false) = rx.recv() {
                if writable && let Some(path) = &path {
                    let snapshot = latest.lock().unwrap().clone();
                    // 持续失败只报告首次，避免频繁修改设置时刷屏。
                    let error = snapshot.save(path).is_err();
                    if !failed.send_replace(error) && error {
                        tracing::warn!(name:"settings_write_failed",target:"app.settings", "");
                    }
                }
            }
        });
        (settings, writer)
    }
    pub fn snapshot(&self) -> Preferences {
        self.latest.lock().unwrap().clone()
    }
    pub fn close(&self) {
        let _ = self.wake.send(true);
    }
}

impl super::Controller {
    pub fn preferences(&self) -> Preferences {
        self.settings.snapshot()
    }
    pub fn settings_failed(&self) -> bool {
        *self.settings.failed.borrow()
    }
    pub fn configure(&self, change: impl FnOnce(&mut Preferences)) {
        change(&mut self.settings.latest.lock().unwrap());
        let _ = self.settings.wake.try_send(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replaces_and_validates_preferences() {
        let dir = std::env::temp_dir().join(format!("rainfall-settings-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("settings.json");
        let mut p = Preferences::load(&path).unwrap();
        p.save(&path).unwrap();
        p.directory = Some(dir.to_string_lossy().into_owned());
        p.theme = 3;
        p.backdrop = 4;
        p.toast_placement = 5;
        p.palette = Some("RF1-B7EAD4-73BDF5-303438-EEF5FB-A3ADBB".into());
        p.font_size = 15;
        p.scale = 125;
        p.refresh_ms = 500;
        p.list_style = 1;
        p.rate = RATES[3];
        p.completion = 2;
        p.keep = false;
        p.network.proxy_mode = rainfall_engine::transfer::routing::ProxyMode::Manual;
        p.network.proxy_url = "socks5://127.0.0.1:7897".into();
        p.network.direct_rules = vec!["mirrors.example.edu.cn".into()];
        p.network.mirrors[0].enabled = true;
        p.save(&path).unwrap();
        assert_eq!(Preferences::load(&path).unwrap(), p);
        fs::write(&path, r#"{"version":1,"theme":2}"#).unwrap();
        let partial = Preferences::load(&path).unwrap();
        assert_eq!(partial.font_size, 13);
        assert_eq!(partial.toast_placement, 2);
        assert_eq!(partial.network, NetworkPolicy::default());
        for invalid in [
            r#"{"version":1,"directory":"relative"}"#,
            "{",
            r#"{"version":2}"#,
            r#"{"version":1,"density":3}"#,
            r#"{"version":1,"list_style":2}"#,
            r#"{"version":1,"completion":3}"#,
            r#"{"version":1,"theme":4}"#,
            r#"{"version":1,"backdrop":5}"#,
            r#"{"version":1,"toast_placement":6}"#,
            r#"{"version":1,"font_size":9}"#,
            r#"{"version":1,"scale":200}"#,
            r#"{"version":1,"refresh_ms":333}"#,
            r#"{"version":1,"network":{"proxy_mode":"Manual","proxy_url":"http://u:p@127.0.0.1:7897"}}"#,
        ] {
            fs::write(&path, invalid).unwrap();
            let (s, worker) = Settings::open(Some(dir.clone()));
            assert!(*s.failed.borrow());
            s.wake.send(false).unwrap();
            s.close();
            worker.join().unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
        }
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}

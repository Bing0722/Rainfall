//! 只接收应用静态事件名与白名单字段。后台线程独占滚动文件，业务线程不等待磁盘。
use std::{
    fmt::Write as _,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use time::{Date, OffsetDateTime};
use tracing::{
    Event, Subscriber,
    field::{Field, Visit},
};
use tracing_appender::{
    non_blocking::{ErrorCounter, NonBlocking, NonBlockingBuilder, WorkerGuard},
    rolling::{RollingFileAppender, Rotation},
};
use tracing_subscriber::{Layer, layer::Context, prelude::*};

const BUDGET: u64 = 50 * 1024 * 1024;

/// 只处理本应用的历史日文件，保留当天正在写入的文件和其他用户文件。
fn prune(dir: &Path, today: Date, budget: u64) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(day) = name
            .to_str()
            .and_then(|s| s.strip_prefix("rainfall."))
            .and_then(|s| s.strip_suffix(".log"))
            .and_then(|s| {
                Date::parse(s, time::macros::format_description!("[year]-[month]-[day]")).ok()
            })
        else {
            continue;
        };
        if let Ok(meta) = entry.metadata()
            && meta.is_file()
            && day <= today
        {
            files.push((day, meta.len(), entry.path()));
        }
    }
    files.sort_unstable();
    let mut used = 0u64;
    for (day, len, path) in files.into_iter().rev() {
        used = used.saturating_add(len);
        if day < today && (used > budget || (today - day).whole_days() >= 7) {
            let _ = fs::remove_file(path);
        }
    }
}

struct Daily {
    file: RollingFileAppender,
    dir: PathBuf,
    day: Date,
}
impl Write for Daily {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let n = self.file.write(bytes)?;
        let today = OffsetDateTime::now_utc().date();
        if today != self.day {
            self.day = today;
            prune(&self.dir, today, BUDGET);
        }
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

fn writer(base: &Path) -> Option<(NonBlocking, WorkerGuard)> {
    let dir = base.join("logs");
    let file = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("rainfall")
        .filename_suffix("log")
        .build(&dir)
        .ok()?;
    let day = OffsetDateTime::now_utc().date();
    prune(&dir, day, BUDGET);
    Some(
        NonBlockingBuilder::default()
            .buffered_lines_limit(4096)
            .lossy(true)
            .finish(Daily { file, dir, day }),
    )
}

struct Fields(String);
impl Fields {
    fn number(&mut self, field: &Field, value: impl std::fmt::Display) {
        let key = field.name();
        if matches!(
            key,
            "task_id"
                | "generation"
                | "sequence"
                | "active"
                | "attempt"
                | "delay_ms"
                | "segment"
                | "segments"
                | "bytes"
                | "status"
                | "tasks"
                | "schema"
                | "line"
                | "thread_id"
                | "source_id"
                | "os_code"
                | "dropped"
                | "lite"
                | "resumable"
                | "created"
                | "elapsed_ms"
        ) {
            let _ = write!(self.0, " {key}={value}");
        }
    }
}
impl Visit for Fields {
    // 不格式化任意 Debug 对象，避免网络错误链、路径或凭据进入队列。
    fn record_debug(&mut self, _: &Field, _: &dyn std::fmt::Debug) {}
    fn record_i64(&mut self, f: &Field, v: i64) {
        self.number(f, v)
    }
    fn record_u64(&mut self, f: &Field, v: u64) {
        self.number(f, v)
    }
    fn record_bool(&mut self, f: &Field, v: bool) {
        self.number(f, v)
    }
    fn record_str(&mut self, f: &Field, v: &str) {
        let key = f.name();
        if matches!(key, "state" | "from" | "to" | "reason" | "operation")
            && matches!(
                v,
                "Queued"
                    | "Probing"
                    | "Downloading"
                    | "Pausing"
                    | "Paused"
                    | "WaitingRetry"
                    | "Verifying"
                    | "Failed"
                    | "Completed"
                    | "Canceled"
                    | "restart"
                    | "space"
                    | "disk"
                    | "auth"
                    | "forbidden"
                    | "server"
                    | "throttled"
                    | "redirect"
                    | "incomplete"
                    | "response"
                    | "connect"
                    | "permission"
                    | "missing"
                    | "proxy"
                    | "http"
                    | "timeout"
                    | "network"
                    | "circuit"
                    | "segment"
                    | "exhausted"
                    | "migration"
                    | "newer"
                    | "busy"
                    | "storage"
                    | "open"
                    | "load"
                    | "save"
                    | "remove"
                    | "clean_exit"
                    | "verify"
                    | "changed"
                    | "unknown"
            )
        {
            let _ = write!(self.0, " {key}={v}");
        }
    }
}

struct Diagnostics {
    output: Option<NonBlocking>,
    session: i128,
}
impl<S: Subscriber> Layer<S> for Diagnostics {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let meta = event.metadata();
        let mut fields = Fields(format!(
            "{} {} {} event={} session_id={} version={}",
            OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000,
            meta.level(),
            meta.target(),
            meta.name(),
            self.session,
            env!("CARGO_PKG_VERSION")
        ));
        event.record(&mut fields);
        fields.0.push('\n');
        if let Some(mut writer) = self.output.clone() {
            let _ = writer.write_all(fields.0.as_bytes());
        }
        if cfg!(debug_assertions) || self.output.is_none() {
            let _ = io::stderr().write_all(fields.0.as_bytes());
        }
    }
}

/// 由进程入口持有。队列饱和时优先保证下载继续执行。
pub struct Guard {
    counter: ErrorCounter,
    _worker: WorkerGuard,
}
impl Drop for Guard {
    fn drop(&mut self) {
        let dropped = self.counter.dropped_lines();
        if dropped > 0 {
            tracing::warn!(name:"queue_overflow",target:"app.startup",dropped);
        }
    }
}

fn diagnostics(output: Option<NonBlocking>) -> impl Layer<tracing_subscriber::Registry> {
    let limit = if cfg!(debug_assertions) {
        tracing::Level::DEBUG
    } else {
        tracing::Level::WARN
    };
    Diagnostics {
        output,
        session: OffsetDateTime::now_utc().unix_timestamp_nanos(),
    }
    .with_filter(tracing_subscriber::filter::filter_fn(move |m| {
        *m.level() <= limit
            && m.module_path().is_some_and(|p| p.starts_with("rainfall"))
            && m.target().starts_with("app.")
    }))
}

/// 仅主实例安装一次。无可写目录时保留标准错误输出。
pub fn init(base: Option<&Path>) -> Option<Guard> {
    let pair = base.and_then(writer);
    let output = pair.as_ref().map(|(w, _)| w.clone());
    tracing::subscriber::set_global_default(
        tracing_subscriber::registry().with(diagnostics(output)),
    )
    .ok()?;
    install_panic_hook();
    pair.map(|(w, worker)| Guard {
        counter: w.error_counter(),
        _worker: worker,
    })
}

/// 不记录 panic 载荷、线程名称或构建机绝对路径，保留原有异常处理。
fn install_panic_hook() {
    use std::hash::{DefaultHasher, Hash, Hasher};
    fn identifier(value: impl Hash) -> u64 {
        let mut hash = DefaultHasher::new();
        value.hash(&mut hash);
        hash.finish()
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let line = info.location().map(|location| location.line());
        let source_id = info.location().map(|location| identifier(location.file()));
        let thread_id = identifier(std::thread::current().id());
        tracing::error!(name:"panic",target:"app.crash",thread_id,source_id,line);
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_before_queue_and_drains() {
        let dir = std::env::temp_dir().join(format!(
            "rainfall-log-{}",
            OffsetDateTime::now_utc().unix_timestamp_nanos()
        ));
        let (w, g) = writer(&dir).unwrap();
        tracing::subscriber::with_default(
            tracing_subscriber::registry().with(diagnostics(Some(w))),
            || {
                tracing::warn!(name:"safe",target:"app.probe",task_id=42,reason="https://private",token=123,"secret");
                tracing::error!(name:"foreign",target:"http",task_id=7);
            },
        );
        drop(g);
        let logs = dir.join("logs");
        let file = fs::read_dir(&logs).unwrap().next().unwrap().unwrap().path();
        let line = fs::read_to_string(&file).unwrap();
        assert!(
            line.contains("event=safe")
                && line.ends_with(" task_id=42\n")
                && line.lines().count() == 1
        );
        let old = logs.join("rainfall.2001-01-01.log");
        let recent = logs.join("rainfall.2001-01-08.log");
        let unrelated = logs.join("other.log");
        for path in [&old, &recent, &unrelated] {
            fs::write(path, "x").unwrap();
        }
        prune(&logs, time::macros::date!(2001 - 01 - 09), 100);
        assert!(!old.exists() && recent.exists());
        prune(&logs, time::macros::date!(2001 - 01 - 09), 0);
        assert!(!recent.exists() && unrelated.exists());
        fs::remove_dir_all(dir).unwrap();
    }
}

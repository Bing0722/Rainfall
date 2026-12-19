//! Blocking operations. Keep the verified handle open until the writer drains.
#[cfg(windows)]
#[path = "delete_windows.rs"]
mod delete;
#[cfg(windows)]
pub(crate) use delete::delete_verified;
#[cfg(not(windows))]
pub(crate) fn delete_verified(_: &TaskRecord) -> Result<(), TargetError> {
    Err(io::ErrorKind::Unsupported.into())
}
use rainfall_domain::{LocalFile, TaskRecord, download_name};
use std::{
    fs::{File, OpenOptions},
    io,
    path::Path,
    time::SystemTime,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TargetError {
    #[error("target missing, changed or replaced")]
    Changed,
    #[error("not enough free space")]
    NoSpace,
    #[error(transparent)]
    Io(#[from] io::Error),
}

fn identity(file: &File) -> io::Result<String> {
    #[cfg(windows)]
    {
        let info = winapi_util::file::information(file)?;
        Ok(format!(
            "{}:{}:{:?}",
            info.volume_serial_number(),
            info.file_index(),
            info.creation_time()
        ))
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = file.metadata()?;
        Ok(format!("{}:{}", m.dev(), m.ino()))
    }
}

fn options() -> OpenOptions {
    let mut options = File::options();
    options.read(true).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ denies replacement or concurrent writes while active.
        options.share_mode(1);
    }
    options
}

/// 容量预警与单任务硬性预检共用 5% 安全余量，乘法提升至宽整数。
pub(crate) fn insufficient(free: i64, required: i64) -> bool {
    i128::from(free) * 100 < i128::from(required) * 105
}

fn preflight(directory: &Path, remaining: Option<i64>) -> Result<(), TargetError> {
    if let Some(n) = remaining
        && insufficient(
            i64::try_from(fs2::available_space(directory)?).unwrap_or(i64::MAX),
            n,
        )
    {
        return Err(TargetError::NoSpace);
    }
    Ok(())
}

fn fallback() -> String {
    let date = httpdate::fmt_http_date(SystemTime::now());
    let month = "JanFebMarAprMayJunJulAugSepOctNovDec"
        .find(&date[8..11])
        .unwrap_or_default()
        / 3
        + 1;
    format!(
        "download-{}{:02}{}-{}",
        &date[12..16],
        month,
        &date[5..7],
        date[17..25].replace(':', "")
    )
}

/// 预览与占位共享叶名净化规则；查询串和片段不能参与扩展名判断。
pub fn suggested_name(url: &str, name: &str) -> String {
    let parsed = reqwest::Url::parse(url.trim()).ok();
    let tail = parsed
        .as_ref()
        .and_then(|u| u.path_segments()?.next_back())
        .unwrap_or_default();
    download_name(name.trim(), "", tail, "download", 0)
}

/// Called only after the scheduler has durably committed a zero-offset run.
pub fn reserve(task: &mut TaskRecord, disposition: &str, tail: &str) -> Result<File, TargetError> {
    // 在阻塞工作线程中按需创建，取消新建或探测失败不会留下空分类目录。
    std::fs::create_dir_all(&task.directory)?;
    let directory = Path::new(&task.directory).canonicalize()?;
    preflight(&directory, task.segments.total())?;
    let default = fallback();
    for index in 0..=u32::MAX {
        let name = download_name(&task.name, disposition, tail, &default, index);
        let path = directory.join(&name);
        let path = path
            .to_str()
            .ok_or(io::Error::from(io::ErrorKind::InvalidInput))?;
        let file = match options().create_new(true).open(path) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            result => result?,
        };
        task.identity = Some(identity(&file)?);
        task.path = Some(path.to_owned());
        task.name = name;
        if let Some(n) = task.segments.total() {
            file.set_len(n as u64)?
        }
        return Ok(file);
    }
    Err(io::Error::from(io::ErrorKind::AlreadyExists).into())
}

pub fn verify(task: &TaskRecord) -> Result<(), TargetError> {
    open_verified(task).map(drop)
}

/// 将已核对身份的句柄交给只读校验者，避免检查后按路径再次打开另一文件。
pub fn open_verified(task: &TaskRecord) -> Result<File, TargetError> {
    let path = task.path.as_deref().ok_or(TargetError::Changed)?;
    let file = File::open(path).map_err(|_| TargetError::Changed)?;
    check(task, &file)?;
    Ok(file)
}

fn modified(file: &File) -> io::Result<u128> {
    file.metadata()?
        .modified()?
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .map_err(io::Error::other)
}

pub fn inspect(task: &TaskRecord) -> LocalFile {
    let Some(path) = &task.path else {
        return LocalFile::Normal;
    };
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return LocalFile::Missing,
        Err(_) => return LocalFile::Unavailable,
    };
    match check(task, &file) {
        Ok(()) => LocalFile::Normal,
        Err(TargetError::Changed) => LocalFile::Modified,
        Err(_) => LocalFile::Unavailable,
    }
}

/// Capture the time only after the last writer has closed its handle.
pub fn checkpoint(task: &TaskRecord) -> Result<String, TargetError> {
    let file = File::open(task.path.as_deref().ok_or(TargetError::Changed)?)?;
    check(task, &file)?;
    Ok(format!("{}|{}", identity(&file)?, modified(&file)?))
}

pub fn begin_write(task: &mut TaskRecord) {
    if let Some(key) = task.identity.as_mut()
        && let Some(i) = key.find('|')
    {
        key.truncate(i)
    }
}

fn check(task: &TaskRecord, file: &File) -> Result<(), TargetError> {
    let meta = file.metadata()?;
    let expected = task
        .segments
        .total()
        .unwrap_or_else(|| task.segments.downloaded());
    let key = task.identity.as_deref().ok_or(TargetError::Changed)?;
    let (id, time) = key
        .split_once('|')
        .map_or((key, None), |(id, time)| (id, Some(time)));
    if let Some(time) = time
        && time.parse::<u128>().ok() != Some(modified(file)?)
    {
        return Err(TargetError::Changed);
    }
    if time.is_none()
        && matches!(
            task.state,
            rainfall_domain::TaskState::Completed
                | rainfall_domain::TaskState::Paused
                | rainfall_domain::TaskState::Failed
        )
        && task.updated_at > 0
        && modified(file)? / 1_000_000 > task.updated_at as u128
    {
        return Err(TargetError::Changed);
    }
    if !meta.is_file() || id != identity(file)? || meta.len() != expected as u64 {
        return Err(TargetError::Changed);
    }
    Ok(())
}

pub fn reopen(task: &TaskRecord) -> Result<File, TargetError> {
    let path = Path::new(task.path.as_deref().ok_or(TargetError::Changed)?);
    let file = options().open(path).map_err(|_| TargetError::Changed)?;
    check(task, &file)?;
    preflight(
        path.parent().ok_or(TargetError::Changed)?,
        task.segments
            .total()
            .map(|n| n - task.segments.downloaded()),
    )?;
    Ok(file)
}

#[test]
fn independent_claims_and_replacement_guard() {
    let dir = std::env::temp_dir().join(format!("rainfall-target-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let task = TaskRecord::queued(
        1,
        0,
        String::new(),
        dir.to_str().unwrap().to_owned(),
        "test.bin".into(),
    );
    let claim = || {
        let mut record = task.clone();
        record.segments = crate::SegmentPlanner::default()
            .plan(Some(3), false, false)
            .unwrap();
        drop(reserve(&mut record, "", "").unwrap());
        record
    };
    let (mut a, b) = std::thread::scope(|scope| {
        let one = scope.spawn(claim);
        let two = claim();
        (one.join().unwrap(), two)
    });
    assert_ne!(a.name, b.name);
    drop(reopen(&a).unwrap());
    a.identity = Some(checkpoint(&a).unwrap());
    assert_eq!(inspect(&a), LocalFile::Normal);
    let path = a.path.as_ref().unwrap();
    let moved = dir.join("moved");
    std::fs::rename(path, &moved).unwrap();
    assert_eq!(inspect(&a), LocalFile::Missing);
    std::fs::rename(&moved, path).unwrap();
    assert_eq!(inspect(&a), LocalFile::Normal);
    let file = File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1))
        .unwrap();
    drop(file);
    assert_eq!(inspect(&a), LocalFile::Modified);
    assert!(reopen(&a).is_err());
    std::fs::rename(path, &moved).unwrap();
    assert!(verify(&a).is_err());
    std::fs::write(path, b"new").unwrap();
    assert!(reopen(&a).is_err());
    assert_eq!(std::fs::read(path).unwrap(), b"new");
    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(moved).unwrap();
    std::fs::remove_file(b.path.unwrap()).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

use super::{TargetError, TaskRecord, check};
use std::{
    fs::File,
    io,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
};
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
    FileDispositionInfo, SetFileInformationByHandle,
};

#[allow(unsafe_code)]
pub(crate) fn delete_verified(task: &TaskRecord) -> Result<(), TargetError> {
    let path = task.path.as_deref().ok_or(TargetError::Changed)?;
    let file = File::options()
        .access_mode(DELETE | FILE_READ_ATTRIBUTES)
        .share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    check(task, &file)?;
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: the exclusive handle and matching disposition buffer remain valid
    // for the synchronous call. No second lookup of the pathname is made.
    let ok = unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            std::ptr::from_ref(&info).cast(),
            std::mem::size_of_val(&info) as u32,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(())
}

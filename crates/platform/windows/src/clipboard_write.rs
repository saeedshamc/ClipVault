//! Write multi-format payloads back to the Windows clipboard.

use clipvault_core::model::FormatPayload;
use clipvault_platform::PlatformError;

/// Set the system clipboard to the given formats (best-effort).
pub fn set_clipboard(formats: &[FormatPayload]) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        win::set_clipboard(formats)
    }
    #[cfg(not(windows))]
    {
        let _ = formats;
        Err(PlatformError::Unavailable(
            "clipboard write requires a Windows host".into(),
        ))
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use std::thread;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
    };

    const CF_UNICODETEXT: u32 = 13;

    pub fn set_clipboard(formats: &[FormatPayload]) -> Result<(), PlatformError> {
        for attempt in 0..5 {
            let opened = unsafe { OpenClipboard(ptr::null_mut()) };
            if opened != 0 {
                let result = unsafe { write_and_close(formats) };
                return result;
            }
            if attempt + 1 < 5 {
                thread::sleep(Duration::from_millis(50));
            }
        }
        Err(PlatformError::Operation(
            "OpenClipboard failed after retries".into(),
        ))
    }

    unsafe fn write_and_close(formats: &[FormatPayload]) -> Result<(), PlatformError> {
        if EmptyClipboard() == 0 {
            CloseClipboard();
            return Err(PlatformError::Operation("EmptyClipboard failed".into()));
        }

        for format in formats {
            let Some(data) = &format.inline_data else {
                // Blob-backed formats must be materialized by the caller.
                continue;
            };
            match format.mime.as_str() {
                "text/plain" => {
                    let wide: Vec<u16> = String::from_utf8_lossy(data)
                        .encode_utf16()
                        .chain(std::iter::once(0))
                        .collect();
                    let bytes =
                        std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
                    set_global(CF_UNICODETEXT, bytes)?;
                }
                "text/html" => {
                    let fmt = RegisterClipboardFormatW(wide("HTML Format").as_ptr());
                    if fmt != 0 {
                        set_global(fmt, data)?;
                    }
                }
                "text/rtf" => {
                    let fmt = RegisterClipboardFormatW(wide("Rich Text Format").as_ptr());
                    if fmt != 0 {
                        set_global(fmt, data)?;
                    }
                }
                "image/png" => {
                    let fmt = RegisterClipboardFormatW(wide("PNG").as_ptr());
                    if fmt != 0 {
                        set_global(fmt, data)?;
                    }
                }
                _ => {}
            }
        }

        CloseClipboard();
        Ok(())
    }

    unsafe fn set_global(format: u32, bytes: &[u8]) -> Result<(), PlatformError> {
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        if handle.is_null() {
            return Err(PlatformError::Operation("GlobalAlloc failed".into()));
        }
        let locked = GlobalLock(handle);
        if locked.is_null() {
            return Err(PlatformError::Operation("GlobalLock failed".into()));
        }
        ptr::copy_nonoverlapping(bytes.as_ptr(), locked.cast(), bytes.len());
        GlobalUnlock(handle);
        if SetClipboardData(format, handle as HANDLE).is_null() {
            return Err(PlatformError::Operation("SetClipboardData failed".into()));
        }
        Ok(())
    }

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }
}

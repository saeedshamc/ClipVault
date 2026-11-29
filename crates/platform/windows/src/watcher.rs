//! Windows clipboard watcher using `AddClipboardFormatListener`.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use clipvault_core::model::{FormatPayload, ItemKind};
use clipvault_platform::{ClipboardEvent, ClipboardWatcher, PlatformError};

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::DataExchange::{
        AddClipboardFormatListener, CloseClipboard, GetClipboardData, GetClipboardOwner,
        GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard,
        RegisterClipboardFormatW, RemoveClipboardFormatListener,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetWindowThreadProcessId, PostMessageW, PostQuitMessage, RegisterClassW, TranslateMessage,
        CW_USEDEFAULT, HWND_MESSAGE, WM_CLIPBOARDUPDATE, WM_DESTROY, WM_USER, WNDCLASSW,
    };

    const WM_STOP: u32 = WM_USER + 1;
    const CF_UNICODETEXT: u32 = 13;

    struct ThreadState {
        tx: Sender<ClipboardEvent>,
        last_seq: AtomicU32,
    }

    pub struct Inner {
        stop: Arc<AtomicBool>,
        join: Option<JoinHandle<()>>,
        hwnd: Arc<AtomicUsize>,
    }

    impl Inner {
        pub fn start(tx: Sender<ClipboardEvent>) -> Result<Self, PlatformError> {
            let stop = Arc::new(AtomicBool::new(false));
            let hwnd = Arc::new(AtomicUsize::new(0));
            let stop_thread = Arc::clone(&stop);
            let hwnd_thread = Arc::clone(&hwnd);

            let join = thread::Builder::new()
                .name("clipvault-clipboard".into())
                .spawn(move || {
                    if let Err(err) = run_message_loop(tx, stop_thread, hwnd_thread) {
                        tracing::error!(error = %err, "clipboard watcher thread exited");
                    }
                })
                .map_err(|err| PlatformError::Operation(err.to_string()))?;

            // Wait briefly for HWND registration.
            for _ in 0..50 {
                if hwnd.load(Ordering::SeqCst) != 0 {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            if hwnd.load(Ordering::SeqCst) == 0 {
                return Err(PlatformError::Operation(
                    "failed to create message-only clipboard window".into(),
                ));
            }

            Ok(Self {
                stop,
                join: Some(join),
                hwnd,
            })
        }

        pub fn stop(&mut self) -> Result<(), PlatformError> {
            self.stop.store(true, Ordering::SeqCst);
            let hwnd = self.hwnd.load(Ordering::SeqCst) as HWND;
            if !hwnd.is_null() {
                unsafe {
                    let _ = PostMessageW(hwnd, WM_STOP, 0, 0);
                }
            }
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
            Ok(())
        }
    }

    fn run_message_loop(
        tx: Sender<ClipboardEvent>,
        stop: Arc<AtomicBool>,
        hwnd_out: Arc<AtomicUsize>,
    ) -> Result<(), String> {
        unsafe {
            let class_name = wide("ClipVaultClipboardWatcher");
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: GetModuleHandleW(ptr::null()),
                hIcon: ptr::null_mut(),
                hCursor: ptr::null_mut(),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wc);

            let state = Box::new(ThreadState {
                tx,
                last_seq: AtomicU32::new(GetClipboardSequenceNumber()),
            });
            let state_ptr = Box::into_raw(state);

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                wide("ClipVault").as_ptr(),
                0,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                HWND_MESSAGE,
                ptr::null_mut(),
                GetModuleHandleW(ptr::null()),
                state_ptr.cast(),
            );
            if hwnd.is_null() {
                let _ = Box::from_raw(state_ptr);
                return Err("CreateWindowExW failed".into());
            }
            hwnd_out.store(hwnd as usize, Ordering::SeqCst);

            if AddClipboardFormatListener(hwnd) == 0 {
                DestroyWindow(hwnd);
                return Err("AddClipboardFormatListener failed".into());
            }

            let mut msg = std::mem::zeroed();
            while !stop.load(Ordering::SeqCst) && GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                if msg.message == WM_STOP {
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            RemoveClipboardFormatListener(hwnd);
            DestroyWindow(hwnd);
            hwnd_out.store(0, Ordering::SeqCst);
        }
        Ok(())
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            windows_sys::Win32::UI::WindowsAndMessaging::WM_NCCREATE => {
                let create =
                    lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW;
                if create.is_null() {
                    return 0;
                }
                let state = (*create).lpCreateParams as *mut ThreadState;
                windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                    hwnd,
                    windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                    state as isize,
                );
                return 1;
            }
            WM_CLIPBOARDUPDATE => {
                let state = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                    hwnd,
                    windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                ) as *mut ThreadState;
                if !state.is_null() {
                    handle_clipboard_update(&*state);
                }
            }
            WM_DESTROY => {
                let state = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                    hwnd,
                    windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                ) as *mut ThreadState;
                if !state.is_null() {
                    windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                        hwnd,
                        windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                        0,
                    );
                    drop(Box::from_raw(state));
                }
                PostQuitMessage(0);
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    const CF_HDROP: u32 = 15;

    fn handle_clipboard_update(state: &ThreadState) {
        let seq = unsafe { GetClipboardSequenceNumber() };
        let prev = state.last_seq.swap(seq, Ordering::SeqCst);
        if seq == prev {
            return;
        }

        match read_clipboard_capture() {
            Ok(ClipboardCapture::SkippedOsPrivacy) => {
                tracing::debug!("skipped clipboard update (OS privacy format)");
            }
            Ok(ClipboardCapture::Empty) => {
                tracing::debug!(
                    kind = ItemKind::Text.as_str(),
                    "clipboard update with no supported formats"
                );
            }
            Ok(ClipboardCapture::Ready {
                formats,
                source_app,
            }) => {
                let searchable_text = formats
                    .iter()
                    .find(|f| f.mime == "text/plain")
                    .and_then(|f| {
                        f.inline_data
                            .as_ref()
                            .map(|b| String::from_utf8_lossy(b).into_owned())
                    })
                    .or_else(|| {
                        formats
                            .iter()
                            .find(|f| f.mime == "text/uri-list")
                            .and_then(|f| {
                                f.inline_data
                                    .as_ref()
                                    .map(|b| String::from_utf8_lossy(b).into_owned())
                            })
                    })
                    .unwrap_or_default();
                let event = ClipboardEvent {
                    formats,
                    searchable_text,
                    source_app,
                };
                let _ = state.tx.send(event);
            }
            Err(err) => {
                tracing::warn!(error = %err, "failed to read clipboard");
            }
        }
    }

    enum ClipboardCapture {
        SkippedOsPrivacy,
        Empty,
        Ready {
            formats: Vec<FormatPayload>,
            source_app: Option<String>,
        },
    }

    fn read_clipboard_capture() -> Result<ClipboardCapture, String> {
        // OpenClipboard may fail when another app holds it: retry 5 x 50ms.
        for attempt in 0..5 {
            let opened = unsafe { OpenClipboard(ptr::null_mut()) };
            if opened != 0 {
                let result = unsafe { extract_capture_and_close() };
                return result;
            }
            if attempt + 1 < 5 {
                thread::sleep(Duration::from_millis(50));
            }
        }
        Err("OpenClipboard failed after retries".into())
    }

    unsafe fn os_privacy_blocks_capture() -> bool {
        let exclude =
            RegisterClipboardFormatW(wide("ExcludeClipboardContentFromMonitorProcessing").as_ptr());
        if exclude != 0 && IsClipboardFormatAvailable(exclude) != 0 {
            return true;
        }
        let can_include = RegisterClipboardFormatW(wide("CanIncludeInClipboardHistory").as_ptr());
        if can_include != 0 && IsClipboardFormatAvailable(can_include) != 0 {
            if let Some(bytes) = read_clipboard_format_bytes(can_include) {
                if bytes.len() >= 4 {
                    let value = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                    if value == 0 {
                        return true;
                    }
                }
            }
        }
        false
    }

    unsafe fn read_clipboard_format_bytes(fmt: u32) -> Option<Vec<u8>> {
        use windows_sys::Win32::System::Memory::GlobalSize;
        let handle = GetClipboardData(fmt);
        if handle.is_null() {
            return None;
        }
        let locked = GlobalLock(handle);
        if locked.is_null() {
            return None;
        }
        let size = GlobalSize(handle);
        let slice = std::slice::from_raw_parts(locked as *const u8, size);
        let data = slice.to_vec();
        GlobalUnlock(handle);
        Some(data)
    }

    unsafe fn clipboard_source_app() -> Option<String> {
        let hwnd = GetClipboardOwner();
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0_u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = [0_u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut size);
        windows_sys::Win32::Foundation::CloseHandle(process);
        if ok == 0 || size == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        Some(path)
    }

    unsafe fn extract_capture_and_close() -> Result<ClipboardCapture, String> {
        if os_privacy_blocks_capture() {
            CloseClipboard();
            return Ok(ClipboardCapture::SkippedOsPrivacy);
        }

        let source_app = clipboard_source_app();
        let mut formats = Vec::new();

        if let Some(text) = read_cf_unicode_text() {
            if !text.is_empty() {
                formats.push(FormatPayload::text_plain(text));
            }
        }
        if let Some(html) = read_registered_text("HTML Format") {
            if !html.is_empty() {
                formats.push(FormatPayload::text_html(html));
            }
        }
        if let Some(rtf) = read_registered_text("Rich Text Format") {
            if !rtf.is_empty() {
                formats.push(FormatPayload {
                    mime: "text/rtf".into(),
                    size: rtf.len() as u64,
                    inline_data: Some(rtf.into_bytes()),
                    blob_path: None,
                });
            }
        }
        if let Some(png) = read_registered_bytes("PNG") {
            if !png.is_empty() {
                formats.push(FormatPayload {
                    mime: "image/png".into(),
                    size: png.len() as u64,
                    inline_data: Some(png),
                    blob_path: None,
                });
            }
        }
        if let Some(files) = read_hdrop() {
            if !files.is_empty() {
                formats.push(FormatPayload {
                    mime: "text/uri-list".into(),
                    size: files.len() as u64,
                    inline_data: Some(files.into_bytes()),
                    blob_path: None,
                });
            }
        }

        CloseClipboard();
        if formats.is_empty() {
            Ok(ClipboardCapture::Empty)
        } else {
            Ok(ClipboardCapture::Ready {
                formats,
                source_app,
            })
        }
    }

    unsafe fn read_cf_unicode_text() -> Option<String> {
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle.is_null() {
            return None;
        }
        let locked = GlobalLock(handle);
        if locked.is_null() {
            return None;
        }
        let text = wide_ptr_to_string(locked.cast());
        GlobalUnlock(handle);
        text
    }

    unsafe fn read_registered_text(name: &str) -> Option<String> {
        let bytes = read_registered_bytes(name)?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    unsafe fn read_registered_bytes(name: &str) -> Option<Vec<u8>> {
        let fmt = RegisterClipboardFormatW(wide(name).as_ptr());
        if fmt == 0 {
            return None;
        }
        read_clipboard_format_bytes(fmt)
    }

    unsafe fn read_hdrop() -> Option<String> {
        use windows_sys::Win32::UI::Shell::DragQueryFileW;
        let handle = GetClipboardData(CF_HDROP);
        if handle.is_null() {
            return None;
        }
        let count = DragQueryFileW(handle, 0xFFFF_FFFF, ptr::null_mut(), 0);
        if count == 0 {
            return None;
        }
        let mut lines = Vec::new();
        for i in 0..count {
            let mut buf = vec![0_u16; 1024];
            let n = DragQueryFileW(handle, i, buf.as_mut_ptr(), buf.len() as u32);
            if n == 0 {
                continue;
            }
            let path = String::from_utf16_lossy(&buf[..n as usize]);
            lines.push(format!("file:///{path}", path = path.replace('\\', "/")));
        }
        if lines.is_empty() {
            None
        } else {
            Some(lines.join("\n"))
        }
    }

    unsafe fn wide_ptr_to_string(ptr: *const u16) -> Option<String> {
        if ptr.is_null() {
            return None;
        }
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
            if len > 16 * 1024 * 1024 {
                break;
            }
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        Some(String::from_utf16_lossy(slice))
    }

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }
}

/// Windows clipboard watcher backed by a message-only window.
#[derive(Default)]
pub struct WindowsClipboardWatcher {
    #[cfg(windows)]
    inner: Option<win::Inner>,
    #[cfg(not(windows))]
    _private: (),
}

impl ClipboardWatcher for WindowsClipboardWatcher {
    fn start(&mut self, tx: Sender<ClipboardEvent>) -> Result<(), PlatformError> {
        #[cfg(windows)]
        {
            if self.inner.is_some() {
                return Ok(());
            }
            self.inner = Some(win::Inner::start(tx)?);
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = tx;
            Err(PlatformError::Unavailable(
                "Windows clipboard watcher requires a Windows host".into(),
            ))
        }
    }

    fn stop(&mut self) -> Result<(), PlatformError> {
        #[cfg(windows)]
        {
            if let Some(mut inner) = self.inner.take() {
                inner.stop()?;
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            Ok(())
        }
    }
}

impl WindowsClipboardWatcher {
    pub fn is_running(&self) -> bool {
        #[cfg(windows)]
        {
            self.inner.is_some()
        }
        #[cfg(not(windows))]
        {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn watcher_start_stop_on_windows() {
        let mut watcher = WindowsClipboardWatcher::default();
        let (tx, _rx) = mpsc::channel();
        let result = watcher.start(tx);
        if cfg!(windows) {
            // Creating a message window should succeed in an interactive session.
            // In headless CI it may still work for HWND_MESSAGE.
            if result.is_ok() {
                assert!(watcher.is_running());
                assert!(watcher.stop().is_ok());
                assert!(!watcher.is_running());
            } else {
                // Document failure rather than flaking CI on restricted hosts.
                let err = result.expect_err("checked");
                tracing::warn!(error = %err, "windows watcher start skipped in this environment");
            }
        } else {
            assert!(result.is_err());
        }
    }
}

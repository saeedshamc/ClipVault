//! HKCU Run-key autostart for the ClipVault daemon.

use std::path::PathBuf;

use clipvault_platform::{Autostart, PlatformError};

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "ClipVault";

/// Installs/removes `HKCU\...\Run\ClipVault`.
#[derive(Debug, Default)]
pub struct WindowsAutostart {
    /// Absolute path to `clipvault-daemon.exe`. When `None`, uses current exe.
    pub exe_path: Option<PathBuf>,
}

impl WindowsAutostart {
    fn target_command(&self) -> Result<String, PlatformError> {
        let path = match &self.exe_path {
            Some(p) => p.clone(),
            None => std::env::current_exe()
                .map_err(|err| PlatformError::Operation(format!("current_exe failed: {err}")))?,
        };
        Ok(format!("\"{}\" run", path.display()))
    }
}

impl Autostart for WindowsAutostart {
    fn install(&self) -> Result<(), PlatformError> {
        #[cfg(windows)]
        {
            let command = self.target_command()?;
            registry::set_run_value(VALUE_NAME, &command)
        }
        #[cfg(not(windows))]
        {
            Err(PlatformError::Unavailable(
                "Windows autostart requires a Windows host".into(),
            ))
        }
    }

    fn uninstall(&self) -> Result<(), PlatformError> {
        #[cfg(windows)]
        {
            registry::delete_run_value(VALUE_NAME)
        }
        #[cfg(not(windows))]
        {
            Err(PlatformError::Unavailable(
                "Windows autostart requires a Windows host".into(),
            ))
        }
    }

    fn is_installed(&self) -> Result<bool, PlatformError> {
        #[cfg(windows)]
        {
            registry::has_run_value(VALUE_NAME)
        }
        #[cfg(not(windows))]
        {
            Err(PlatformError::Unavailable(
                "Windows autostart requires a Windows host".into(),
            ))
        }
    }
}

#[cfg(windows)]
mod registry {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
        HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
    };

    pub fn set_run_value(name: &str, value: &str) -> Result<(), PlatformError> {
        let key = open_run_key(KEY_WRITE)?;
        let name_w = wide(name);
        let mut value_w = wide(value);
        // Include trailing NUL in byte count for REG_SZ.
        let bytes = (value_w.len() * 2) as u32;
        let status = unsafe {
            RegSetValueExW(
                key,
                name_w.as_ptr(),
                0,
                REG_SZ,
                value_w.as_mut_ptr().cast(),
                bytes,
            )
        };
        unsafe {
            RegCloseKey(key);
        }
        if status != ERROR_SUCCESS {
            return Err(PlatformError::Operation(format!(
                "RegSetValueExW failed: {status}"
            )));
        }
        Ok(())
    }

    pub fn delete_run_value(name: &str) -> Result<(), PlatformError> {
        let key = open_run_key(KEY_WRITE)?;
        let name_w = wide(name);
        let status = unsafe { RegDeleteValueW(key, name_w.as_ptr()) };
        unsafe {
            RegCloseKey(key);
        }
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        if status != ERROR_SUCCESS {
            return Err(PlatformError::Operation(format!(
                "RegDeleteValueW failed: {status}"
            )));
        }
        Ok(())
    }

    pub fn has_run_value(name: &str) -> Result<bool, PlatformError> {
        let key = open_run_key(KEY_READ)?;
        let name_w = wide(name);
        let mut kind = 0_u32;
        let mut size = 0_u32;
        let status = unsafe {
            RegQueryValueExW(
                key,
                name_w.as_ptr(),
                ptr::null_mut(),
                &mut kind,
                ptr::null_mut(),
                &mut size,
            )
        };
        unsafe {
            RegCloseKey(key);
        }
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        if status != ERROR_SUCCESS {
            return Err(PlatformError::Operation(format!(
                "RegQueryValueExW failed: {status}"
            )));
        }
        Ok(true)
    }

    fn open_run_key(
        access: u32,
    ) -> Result<windows_sys::Win32::System::Registry::HKEY, PlatformError> {
        let subkey = wide(RUN_SUBKEY);
        let mut key = std::ptr::null_mut();
        let status =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, access, &mut key) };
        if status != ERROR_SUCCESS {
            return Err(PlatformError::Operation(format!(
                "RegOpenKeyExW failed: {status}"
            )));
        }
        Ok(key)
    }

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn install_uninstall_roundtrip() {
        let auto = WindowsAutostart {
            exe_path: Some(PathBuf::from(
                r"C:\Program Files\ClipVault\clipvault-daemon.exe",
            )),
        };
        // Best-effort against the live HKCU; skip soft failures in locked-down CI.
        if auto.install().is_ok() {
            assert!(auto.is_installed().unwrap_or(false));
            assert!(auto.uninstall().is_ok());
        }
    }
}

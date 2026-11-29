//! XDG autostart desktop entry and optional systemd user unit.

use std::path::{Path, PathBuf};

use clipvault_platform::{Autostart, PlatformError};

#[cfg(target_os = "linux")]
const DESKTOP_NAME: &str = "clipvault.desktop";
#[cfg(target_os = "linux")]
const UNIT_NAME: &str = "clipvault.service";

/// Installs XDG autostart (+ optional systemd --user unit when requested).
#[derive(Debug, Clone)]
pub struct LinuxAutostart {
    /// Absolute path to `clipvault-daemon`. Defaults to current executable.
    pub exe_path: Option<PathBuf>,
    /// Also write/enable a systemd user unit.
    pub with_systemd: bool,
}

impl Default for LinuxAutostart {
    fn default() -> Self {
        Self {
            exe_path: None,
            with_systemd: true,
        }
    }
}

impl LinuxAutostart {
    #[cfg(target_os = "linux")]
    fn resolve_exe(&self) -> Result<PathBuf, PlatformError> {
        match &self.exe_path {
            Some(p) => Ok(p.clone()),
            None => std::env::current_exe()
                .map_err(|err| PlatformError::Operation(format!("current_exe failed: {err}"))),
        }
    }

    /// Render the `.desktop` file body (pure, testable without Linux).
    pub fn desktop_entry(exe: &Path) -> String {
        format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=ClipVault\n\
             Comment=Private clipboard history daemon\n\
             Exec=\"{exe}\" run\n\
             Icon=clipvault\n\
             Terminal=false\n\
             Categories=Utility;\n\
             X-GNOME-Autostart-enabled=true\n\
             StartupNotify=false\n",
            exe = exe.display()
        )
    }

    /// Render the systemd user unit body.
    pub fn systemd_unit(exe: &Path) -> String {
        format!(
            "[Unit]\n\
             Description=ClipVault clipboard history daemon\n\
             PartOf=graphical-session.target\n\
             After=graphical-session.target\n\
             \n\
             [Service]\n\
             Type=simple\n\
             ExecStart=\"{exe}\" run\n\
             Restart=on-failure\n\
             RestartSec=2\n\
             \n\
             [Install]\n\
             WantedBy=graphical-session.target\n",
            exe = exe.display()
        )
    }
}

impl Autostart for LinuxAutostart {
    fn install(&self) -> Result<(), PlatformError> {
        #[cfg(target_os = "linux")]
        {
            use std::fs;
            let exe = self.resolve_exe()?;
            let autostart_dir = xdg_config_home()?.join("autostart");
            fs::create_dir_all(&autostart_dir).map_err(|err| {
                PlatformError::Operation(format!("create {}: {err}", autostart_dir.display()))
            })?;
            let desktop_path = autostart_dir.join(DESKTOP_NAME);
            fs::write(&desktop_path, Self::desktop_entry(&exe)).map_err(|err| {
                PlatformError::Operation(format!("write {}: {err}", desktop_path.display()))
            })?;

            if self.with_systemd {
                let unit_dir = xdg_config_home()?.join("systemd/user");
                fs::create_dir_all(&unit_dir).map_err(|err| {
                    PlatformError::Operation(format!("create {}: {err}", unit_dir.display()))
                })?;
                let unit_path = unit_dir.join(UNIT_NAME);
                fs::write(&unit_path, Self::systemd_unit(&exe)).map_err(|err| {
                    PlatformError::Operation(format!("write {}: {err}", unit_path.display()))
                })?;
                let _ = std::process::Command::new("systemctl")
                    .args(["--user", "daemon-reload"])
                    .status();
                let _ = std::process::Command::new("systemctl")
                    .args(["--user", "enable", UNIT_NAME])
                    .status();
            }
            Ok(())
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err(PlatformError::Unavailable(
                "Linux autostart requires a Linux host".into(),
            ))
        }
    }

    fn uninstall(&self) -> Result<(), PlatformError> {
        #[cfg(target_os = "linux")]
        {
            use std::fs;
            let desktop_path = xdg_config_home()?.join("autostart").join(DESKTOP_NAME);
            if desktop_path.exists() {
                fs::remove_file(&desktop_path).map_err(|err| {
                    PlatformError::Operation(format!("remove {}: {err}", desktop_path.display()))
                })?;
            }
            if self.with_systemd {
                let _ = std::process::Command::new("systemctl")
                    .args(["--user", "disable", UNIT_NAME])
                    .status();
                let unit_path = xdg_config_home()?.join("systemd/user").join(UNIT_NAME);
                if unit_path.exists() {
                    let _ = fs::remove_file(&unit_path);
                }
            }
            Ok(())
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err(PlatformError::Unavailable(
                "Linux autostart requires a Linux host".into(),
            ))
        }
    }

    fn is_installed(&self) -> Result<bool, PlatformError> {
        #[cfg(target_os = "linux")]
        {
            let desktop_path = xdg_config_home()?.join("autostart").join(DESKTOP_NAME);
            Ok(desktop_path.exists())
        }
        #[cfg(not(target_os = "linux"))]
        {
            Err(PlatformError::Unavailable(
                "Linux autostart requires a Linux host".into(),
            ))
        }
    }
}

#[cfg(target_os = "linux")]
fn xdg_config_home() -> Result<PathBuf, PlatformError> {
    if let Ok(dir) = std::env::var("XDG_CONFIG_HOME") {
        return Ok(PathBuf::from(dir));
    }
    let home = std::env::var_os("HOME").ok_or_else(|| {
        PlatformError::Operation("HOME is not set; cannot resolve XDG config".into())
    })?;
    Ok(PathBuf::from(home).join(".config"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_entry_contains_exec_run() {
        let body = LinuxAutostart::desktop_entry(Path::new("/usr/bin/clipvault-daemon"));
        assert!(body.contains("Exec=\"/usr/bin/clipvault-daemon\" run"));
        assert!(body.contains("X-GNOME-Autostart-enabled=true"));
    }

    #[test]
    fn systemd_unit_wants_graphical_session() {
        let body = LinuxAutostart::systemd_unit(Path::new("/usr/bin/clipvault-daemon"));
        assert!(body.contains("WantedBy=graphical-session.target"));
        assert!(body.contains("Restart=on-failure"));
    }
}

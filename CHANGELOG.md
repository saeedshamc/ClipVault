# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.6.0] - 2026-11-29

### Added

- Linux X11 clipboard watcher via XFixes selection notifications (CLIPBOARD;
  optional PRIMARY via `watcher.capture_primary`)
- Immediate selection reads with INCR transfer support for large text
- XDG autostart (`~/.config/autostart/clipvault.desktop`) and optional
  systemd `--user` unit (`Restart=on-failure`, `WantedBy=graphical-session.target`)
- Packaging templates under `packaging/linux/`
- Ubuntu CI installs `libxcb` headers for the X11 backend

### Known limitations

- X11 path verified by typecheck + unit tests for desktop/unit file generation;
  live desktop capture needs a Linux session (see `docs/manual-testing.md`)
- Wayland/`wlr-data-control` is not implemented yet (v0.10.0)
- Text-only capture on Linux (rich formats in v0.7.0)

## [0.5.0] - 2026-11-29

### Added

- Single-instance lock, watcher supervisor, graceful shutdown, file logging
- Windows HKCU Run autostart via `install-autostart` / `uninstall-autostart`

### Changed

- Rust toolchain pin follows `stable` (MSRV remains 1.85)

## [0.4.0] - 2026-10-15

### Added

- Versioned IPC, Windows text watcher, daemon + CLI

## [0.3.0] - 2026-10-15

### Added

- blake3 dedupe, size limits, pin-aware retention

## [0.2.0] - 2026-10-15

### Added

- Core model, TOML config, SQLite WAL + FTS5

## [0.1.0] - 2026-10-15

### Added

- Repository foundation

[Unreleased]: https://github.com/saeedshamc/ClipVault/compare/v0.6.0...HEAD
[0.6.0]: https://github.com/saeedshamc/ClipVault/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/saeedshamc/ClipVault/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/saeedshamc/ClipVault/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/saeedshamc/ClipVault/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/saeedshamc/ClipVault/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/saeedshamc/ClipVault/releases/tag/v0.1.0

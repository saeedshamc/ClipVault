# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0] - 2026-11-29

### Added

- Single-instance lock (exclusive lock file on Windows and Linux)
- Watcher supervisor with exponential backoff restart
- Graceful shutdown on Ctrl+C / console close / logoff signals
- Append-only file logging under the platform state directory (metadata only)
- Windows HKCU Run autostart via `install-autostart` / `uninstall-autostart`
- Non-blocking IPC accept loop so shutdown can stop the server cleanly

### Changed

- Rust toolchain pin follows `stable` (MSRV remains 1.85)

## [0.4.0] - 2026-10-15

### Added

- Versioned length-prefixed JSON IPC protocol (`PROTOCOL_VERSION = 1`)
- Windows text clipboard watcher via message-only window +
  `AddClipboardFormatListener` (sequence-number dedupe, OpenClipboard retries)
- Daemon runtime: config load, SQLite store, watcher ingest, retention on capture
- Local IPC server (named pipe on Windows, Unix socket on Linux) via `interprocess`
- CLI: `run`, `ping`, `list`, `search`, `delete`, `clear`, `pause`, `resume`,
  `status`
- Manual test checklist for Windows desktop verification

### Known limitations

- Linux watcher remains a stub (X11 lands in v0.6.0)
- Text-only capture (`CF_UNICODETEXT`); rich formats in v0.7.0

## [0.3.0] - 2026-10-15

### Added

- blake3 content hashing for multi-format clipboard payloads
- `Store::capture` with dedupe (refresh `last_used_at`) and oversized skip+log
- Retention pass by age, item count, and total size; pinned items are never
  auto-deleted
- Unit tests for hashing, capture outcomes, and retention edge cases

## [0.2.0] - 2026-10-15

### Added

- Clipboard domain model with multi-format payloads
- TOML configuration, SQLite WAL + FTS5, CRUD APIs, unit tests

### Changed

- Minimum Rust version raised to 1.85

## [0.1.0] - 2026-10-15

### Added

- Repository foundation: hooks, workspace, CI, dual license, README

[Unreleased]: https://github.com/saeedshamc/ClipVault/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/saeedshamc/ClipVault/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/saeedshamc/ClipVault/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/saeedshamc/ClipVault/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/saeedshamc/ClipVault/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/saeedshamc/ClipVault/releases/tag/v0.1.0

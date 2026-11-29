# Manual testing checklists

Automated tests cover what can run in CI. Platform-specific clipboard and
autostart behavior needs a real desktop session. Use these checklists when a
milestone lands the related feature.

## v0.1.0 — Foundation

- [ ] `cargo fmt --all -- --check` passes locally
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] `cargo test --workspace` passes
- [ ] `cargo run -p clipvault-daemon` prints the version
- [ ] `cargo run -p clipvault-ui` prints the version
- [ ] Commit with a forbidden marker in the message is rejected by `.githooks/commit-msg`

## v0.2.0 — Core storage

- [ ] `cargo test -p clipvault-core` passes (includes file-backed reopen test)
- [ ] Saving a custom `config.toml` and reloading preserves `limits.max_items`
- [ ] (Optional) Open the resolved DB path after a future daemon run and confirm
      `schema_migrations.version = 1`

## v0.4.0 — Windows watcher + daemon IPC

Run from a desktop session (not Session 0 / pure headless without user profile):

1. `cargo run -p clipvault-daemon -- run`
2. In another terminal:
   - `cargo run -p clipvault-daemon -- ping`
   - Copy some text in Notepad
   - `cargo run -p clipvault-daemon -- list`
   - `cargo run -p clipvault-daemon -- search <word>`
   - `cargo run -p clipvault-daemon -- pause` then copy again (must not appear)
   - `cargo run -p clipvault-daemon -- resume`
   - `cargo run -p clipvault-daemon -- clear`
3. Confirm logs never print clipboard contents (only kind/size/hash prefix)

### Known gaps after v0.4.0

- Linux watcher is still a stub (no X11 capture yet)
- Only `CF_UNICODETEXT` is captured (HTML/images later)
- Named pipe ACL is default (current-user restriction hardening later)

## v0.5.0 — Reliability + Windows autostart

1. Start daemon, then start a second `run` — must fail with “already running”
2. `install-autostart` then check `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\ClipVault`
3. `uninstall-autostart` removes the value
4. Ctrl+C the daemon — process exits; lock file is released; logs under the
   platform state `logs/` directory contain only metadata (no clipboard text)

## v0.6.0 — Linux X11 + autostart

Requires a Linux desktop session with `DISPLAY` (X11 or XWayland):

1. Install build deps: `libxcb1-dev libxcb-xfixes0-dev pkg-config`
2. `cargo run -p clipvault-daemon -- run`
3. Copy UTF-8 text in another app; `list` / `search` should show it
4. Set `watcher.capture_primary = true` in config, restart, select text and
   middle-click paste source — PRIMARY captures when supported
5. Copy a very large text selection to exercise INCR (should not hang/crash)
6. `install-autostart` creates `~/.config/autostart/clipvault.desktop` and
   (by default) `~/.config/systemd/user/clipvault.service`
7. `uninstall-autostart` removes them

### Not verified on the Windows development host

X11 capture code is `cfg(target_os = "linux")` and is expected to be validated
on Ubuntu CI compile + a real Linux session using this checklist.

## v0.7.0 — Rich formats + paste-back (Windows)

1. Run the daemon; copy plain text, HTML from a browser, a PNG image, and files
   from Explorer
2. `list` should show kinds such as `text`, `html`, `image`, `files`
3. `paste <id>` should put the item back on the clipboard; pasting into Notepad /
   Paint / Explorer should restore the matching format
4. Confirm a second capture is not created solely from that paste (self-copy guard)
5. Copy a >512 KiB payload and confirm a blob appears under the data `blobs/` dir

## v0.9.0 — Tauri UI + global hotkey

1. Start daemon: `cargo run -p clipvault-daemon -- run`
2. Start UI: `cargo run -p clipvault-ui` (window starts hidden; tray icon appears)
3. Press `Ctrl+Win+V` — history window shows; press again to hide
4. Copy several items; reopen with hotkey; search filters the list
5. Arrow keys move selection; Enter pastes and hides; `P` pins; Delete removes
6. Esc / window close hides (process stays for hotkey); Quit from tray exits
7. CLI: `cargo run -p clipvault-daemon -- pin <id> --pinned true`

## v0.10.0 — Privacy

1. In `config.toml`, set `blocked_apps = ["notepad"]` (or another app), restart
   daemon, copy from that app — item must not appear in `list`
2. Set `ignore_regexes = ['(?i)password\\s*[:=]']`, copy `Password: test` —
   must not appear; copy unrelated text — must appear
3. From an app that sets OS privacy clipboard formats (or a test harness),
   confirm the capture is skipped on Windows
4. Press `Ctrl+Win+P` (UI running) — `status` shows paused; copy is ignored;
   press again to resume
5. Tray → Pause / Resume capture toggles the same flag

## Later milestones

Checklists for Wayland and packaging will be appended when those features are
implemented.

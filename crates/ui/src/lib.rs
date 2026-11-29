//! ClipVault Tauri UI library.

mod commands;

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, WindowEvent,
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// Default global hotkey: Ctrl + Win(Super) + V
pub const DEFAULT_HOTKEY: &str = "Ctrl+Super+V";

/// Pause/resume capture hotkey: Ctrl + Win(Super) + P
pub const PAUSE_HOTKEY: &str = "Ctrl+Super+P";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            commands::list_items,
            commands::search_items,
            commands::paste_item,
            commands::delete_item,
            commands::pin_item,
            commands::daemon_status,
            commands::pause_capture,
            commands::resume_capture,
            commands::toggle_pause,
            commands::get_hotkey_label,
            commands::get_pause_hotkey_label,
        ])
        .setup(|app| {
            let show_i = MenuItem::with_id(app, "show", "Show history", true, None::<&str>)?;
            let pause_i = MenuItem::with_id(
                app,
                "toggle_pause",
                "Pause / Resume capture",
                true,
                None::<&str>,
            )?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &pause_i, &quit_i])?;

            let mut tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("ClipVault")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_history(app),
                    "toggle_pause" => {
                        let _ = commands::toggle_pause();
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_history(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            let _tray = tray.build(app)?;

            app.handle().plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(|app, shortcut, event| {
                        if event.state != ShortcutState::Pressed {
                            return;
                        }
                        let history =
                            Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SUPER), Code::KeyV);
                        let pause =
                            Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SUPER), Code::KeyP);
                        if shortcut == &history {
                            toggle_history(app);
                        } else if shortcut == &pause {
                            match commands::toggle_pause() {
                                Ok(paused) => {
                                    tracing::info!(paused, "capture pause toggled via hotkey");
                                    let _ = app.emit("clipvault-pause", paused);
                                }
                                Err(err) => tracing::warn!(error = %err, "pause toggle failed"),
                            }
                        }
                    })
                    .build(),
            )?;

            app.global_shortcut().register(Shortcut::new(
                Some(Modifiers::CONTROL | Modifiers::SUPER),
                Code::KeyV,
            ))?;
            app.global_shortcut().register(Shortcut::new(
                Some(Modifiers::CONTROL | Modifiers::SUPER),
                Code::KeyP,
            ))?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running ClipVault UI");
}

fn show_history(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.center();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.emit("clipvault-refresh", ());
    }
}

fn toggle_history(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        match window.is_visible() {
            Ok(true) => {
                let _ = window.hide();
            }
            _ => {
                show_history(app);
            }
        }
    }
}

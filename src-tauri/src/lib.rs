mod commands;
mod duplicate_commands;
mod importer;
mod office;
mod office_commands;
mod shortcuts;
mod sources;
mod storage;
mod update_network;
mod updater;
use reader_core::DbState;

use tauri::{
    image::Image,
    menu::{MenuBuilder, MenuItem, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager, PhysicalPosition, PhysicalSize, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const DEFAULT_BOSS_SHORTCUT: &str = "CommandOrControl+Alt+Shift+Z";

#[derive(Clone)]
pub struct TrayModeState {
    pub current: MenuItem<tauri::Wry>,
    pub switch: MenuItem<tauri::Wry>,
}

#[cfg(target_os = "linux")]
fn bring_to_front(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    use gtk::prelude::GtkWindowExt;

    // GTK restores asynchronously, so an immediate set_focus can still see a minimized window.
    window.gtk_window()?.present();
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn bring_to_front(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    window.show()?;
    if window.is_minimized()? {
        window.unminimize()?;
    }
    window.set_focus()
}

fn persist_window_state(window: &tauri::Window<tauri::Wry>) {
    let Some(state) = window.app_handle().try_state::<DbState>() else {
        return;
    };
    if window.is_minimized().unwrap_or(false) {
        return;
    }
    let position = window.outer_position().ok();
    let size = window.inner_size().ok();
    let maximized = window.is_maximized().ok();
    let Ok(connection) = state.0.lock() else {
        return;
    };
    let Ok(mut settings) = reader_core::db::get_settings(&connection) else {
        return;
    };
    if let Some(position) = position {
        settings.window_x = Some(position.x);
        settings.window_y = Some(position.y);
    }
    if let Some(size) = size {
        settings.window_width = size.width;
        settings.window_height = size.height;
    }
    settings.window_maximized = maximized.unwrap_or(settings.window_maximized);
    let _ = reader_core::db::save_settings(&connection, &settings);
}

pub fn persist_webview_window_state(window: &tauri::WebviewWindow<tauri::Wry>) {
    let Some(state) = window.app_handle().try_state::<DbState>() else {
        return;
    };
    if window.is_minimized().unwrap_or(false) {
        return;
    }
    let position = window.outer_position().ok();
    let size = window.inner_size().ok();
    let maximized = window.is_maximized().ok();
    let Ok(connection) = state.0.lock() else {
        return;
    };
    let Ok(mut settings) = reader_core::db::get_settings(&connection) else {
        return;
    };
    if let Some(position) = position {
        settings.window_x = Some(position.x);
        settings.window_y = Some(position.y);
    }
    if let Some(size) = size {
        settings.window_width = size.width;
        settings.window_height = size.height;
    }
    settings.window_maximized = maximized.unwrap_or(settings.window_maximized);
    let _ = reader_core::db::save_settings(&connection, &settings);
}

fn register_default_shortcuts<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> bool {
    for shortcut in [DEFAULT_BOSS_SHORTCUT] {
        let result = app
            .global_shortcut()
            .on_shortcut(shortcut, |app, _shortcut, event| {
                if event.state == ShortcutState::Pressed {
                    let _ = app.emit("global-shortcut-triggered", "toggle-window");
                }
            });
        if let Err(error) = result {
            eprintln!("无法注册全局快捷键 {shortcut}，已跳过：{error}");
            return false;
        }
    }
    true
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let storage = storage::Storage::locate(app)?;
            let db_path = storage.directory.join("office-reader.sqlite");
            let database = DbState::open(&db_path).map_err(|error| error.to_string())?;
            app.manage(database);
            app.manage(commands::ImportManager::default());
            app.manage(shortcuts::ShortcutRegistry::default());

            let mut main =
                tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?;
            if storage.portable {
                main = main.data_directory(storage.directory.join("WebView"));
            }
            app.manage(storage);
            main.build()?;

            let stored_shortcuts = reader_core::db::list_shortcuts(
                &*app
                    .state::<DbState>()
                    .0
                    .lock()
                    .map_err(|error| error.to_string())?,
            )
            .map_err(|error| error.to_string())?;
            let has_stored_boss_key = stored_shortcuts
                .iter()
                .any(|shortcut| shortcut.action == "toggle-window");
            if !has_stored_boss_key && register_default_shortcuts(app.handle()) {
                if let Some(registry) = app.try_state::<shortcuts::ShortcutRegistry>() {
                    if let Ok(mut entries) = registry.0.lock() {
                        entries.insert("toggle-window".into(), DEFAULT_BOSS_SHORTCUT.into());
                    }
                }
                reader_core::db::save_shortcut(
                    &*app
                        .state::<DbState>()
                        .0
                        .lock()
                        .map_err(|error| error.to_string())?,
                    &reader_core::ShortcutDefinition {
                        action: "toggle-window".into(),
                        shortcut: DEFAULT_BOSS_SHORTCUT.into(),
                        enabled: true,
                    },
                )
                .map_err(|error| error.to_string())?;
            }

            let show = MenuItemBuilder::with_id("show", "显示窗口").build(app)?;
            let library = MenuItemBuilder::with_id("library", "打开书库").build(app)?;
            let mode = MenuItemBuilder::with_id("mode", "当前模式：Word")
                .enabled(false)
                .build(app)?;
            let switch_mode =
                MenuItemBuilder::with_id("switch-mode", "切换到 Excel 模式").build(app)?;
            let quit = MenuItemBuilder::with_id("quit", "退出").build(app)?;
            let menu = MenuBuilder::new(app)
                .items(&[&mode, &switch_mode, &show, &library, &quit])
                .build()?;
            app.manage(TrayModeState {
                current: mode.clone(),
                switch: switch_mode.clone(),
            });
            TrayIconBuilder::with_id("main-tray")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "show" | "library" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = bring_to_front(&window);
                        }
                    }
                    "switch-mode" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let mode = app
                                .try_state::<DbState>()
                                .map(|state| {
                                    state
                                        .0
                                        .lock()
                                        .ok()
                                        .and_then(|connection| {
                                            reader_core::db::get_settings(&connection).ok()
                                        })
                                        .map(|settings| settings.reader_mode)
                                        .unwrap_or_else(|| "word".into())
                                })
                                .unwrap_or_else(|| "word".into());
                            let target = if mode == "excel" { "word" } else { "excel" };
                            let _ = window.emit("tray-mode-requested", target);
                            let _ = bring_to_front(&window);
                        }
                    }
                    "quit" => {
                        let _ = app.emit("app-exit-requested", ());
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(window) = tray.app_handle().get_webview_window("main") {
                            let _ = bring_to_front(&window);
                        }
                    }
                })
                .icon(
                    app.default_window_icon()
                        .cloned()
                        .ok_or("missing default icon")?,
                )
                .build(app)?;
            if let Some(window) = app.get_webview_window("main") {
                let state = app.state::<DbState>();
                let settings = reader_core::db::get_settings(
                    &*state.0.lock().map_err(|error| error.to_string())?,
                )
                .map_err(|error| error.to_string())?;
                if settings.always_on_top {
                    window.set_always_on_top(true)?;
                }
                let _ = window.set_title(if settings.reader_mode == "excel" {
                    "Office Reader · Excel 模式"
                } else {
                    "Office Reader · Word 模式"
                });
                let icon_bytes = if settings.reader_mode == "excel" {
                    include_bytes!("../icons/modes/excel-512.png").as_slice()
                } else {
                    include_bytes!("../icons/modes/word-512.png").as_slice()
                };
                if let Ok(icon) = Image::from_bytes(icon_bytes) {
                    let _ = window.set_icon(icon.clone());
                    if let Some(tray) = app.tray_by_id("main-tray") {
                        let _ = tray.set_icon(Some(icon));
                    }
                }
                if let (Some(x), Some(y)) = (settings.window_x, settings.window_y) {
                    let _ = window.set_position(PhysicalPosition::new(x, y));
                }
                let _ = window.set_size(PhysicalSize::new(
                    settings.window_width,
                    settings.window_height,
                ));
                if settings.window_maximized {
                    let _ = window.maximize();
                }
                // Activate once after restoring geometry, without pinning the window.
                bring_to_front(&window)?;
                if let Some(tray) = app.try_state::<TrayModeState>() {
                    let _ = tray.current.set_text(if settings.reader_mode == "excel" {
                        "当前模式：Excel"
                    } else {
                        "当前模式：Word"
                    });
                    let _ = tray.switch.set_text(if settings.reader_mode == "excel" {
                        "切换到 Word 模式"
                    } else {
                        "切换到 Excel 模式"
                    });
                }
                for shortcut in stored_shortcuts
                    .into_iter()
                    .filter(|shortcut| shortcut.enabled)
                {
                    if shortcut.action == "toggle-window" && !has_stored_boss_key {
                        continue;
                    }
                    let action = shortcut.action.clone();
                    if let Err(error) = app.global_shortcut().on_shortcut(
                        shortcut.shortcut.as_str(),
                        move |app, _, event| {
                            if event.state == ShortcutState::Pressed {
                                let _ = app.emit("global-shortcut-triggered", action.clone());
                            }
                        },
                    ) {
                        eprintln!("无法恢复快捷键 {}：{}", shortcut.shortcut, error);
                    } else if let Some(registry) = app.try_state::<shortcuts::ShortcutRegistry>() {
                        if let Ok(mut entries) = registry.0.lock() {
                            entries.insert(shortcut.action, shortcut.shortcut);
                        }
                    }
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_)) {
                persist_window_state(window);
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                persist_window_state(window);
                let close_to_tray = window
                    .app_handle()
                    .try_state::<DbState>()
                    .map(|state| {
                        state
                            .0
                            .lock()
                            .ok()
                            .and_then(|connection| reader_core::db::get_settings(&connection).ok())
                            .map(|settings| settings.close_to_tray)
                            .unwrap_or(true)
                    })
                    .unwrap_or(true);
                if close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else if window.app_handle().emit("app-exit-requested", ()).is_ok() {
                    // Let the reader flush progress and call finalize_exit before closing.
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_books,
            commands::get_book,
            commands::import_book,
            office_commands::export_book_office,
            commands::cancel_import,
            commands::finalize_exit,
            duplicate_commands::find_duplicate_books,
            commands::delete_book,
            commands::rename_book,
            commands::get_chapters,
            commands::get_chapter_content,
            commands::search_library,
            commands::list_favorite_books,
            commands::toggle_favorite,
            commands::list_tags,
            commands::get_book_tags,
            commands::set_book_tags,
            commands::list_notes,
            commands::save_note,
            commands::delete_note,
            commands::save_progress,
            commands::get_progress,
            commands::create_backup,
            commands::create_backup_file,
            commands::restore_backup,
            commands::restore_backup_file,
            commands::set_reader_mode,
            commands::get_reader_mode,
            commands::get_settings,
            commands::update_settings,
            shortcuts::list_shortcuts,
            shortcuts::register_shortcuts,
            shortcuts::detect_shortcut_conflict,
            shortcuts::restore_default_shortcuts,
            shortcuts::update_shortcut,
            commands::toggle_window,
            commands::set_window_state,
            sources::read_source_json,
            storage::storage_info,
            sources::source_probe,
            sources::source_catalog,
            sources::source_search,
            sources::source_chapters,
            sources::source_chapter_content,
            updater::check_update,
            updater::apply_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running Office Reader");
}

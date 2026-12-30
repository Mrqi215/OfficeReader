use reader_core::db;
use reader_core::{DbState, ShortcutDefinition};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[derive(Default)]
pub struct ShortcutRegistry(pub Mutex<HashMap<String, String>>);

const DEFAULT_SHORTCUTS: &[(&str, &str, bool)] = &[
    ("toggle-window", "CommandOrControl+Alt+Shift+Z", true),
    ("toggle-compact", "Escape", true),
];

fn lock<'a>(
    state: &'a State<'_, DbState>,
) -> Result<std::sync::MutexGuard<'a, rusqlite::Connection>, String> {
    state.inner().0.lock().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn register_shortcuts(
    app: AppHandle,
    shortcuts: Vec<ShortcutDefinition>,
    registry: State<'_, ShortcutRegistry>,
    database: State<'_, DbState>,
) -> Result<Vec<ShortcutDefinition>, String> {
    let mut seen = HashMap::new();
    for shortcut in &shortcuts {
        if shortcut.enabled {
            let key = shortcut.shortcut.trim().to_lowercase();
            if let Some(action) = seen.insert(key, shortcut.action.clone()) {
                return Err(format!(
                    "快捷键 {} 与动作 {} 冲突",
                    shortcut.shortcut, action
                ));
            }
        }
    }
    for shortcut in &shortcuts {
        let previous = registry
            .0
            .lock()
            .map_err(|error| error.to_string())?
            .remove(&shortcut.action);
        if let Some(previous) = previous {
            let _ = app.global_shortcut().unregister(previous.as_str());
        }
        if shortcut.enabled {
            let action = shortcut.action.clone();
            if let Err(error) = app.global_shortcut().on_shortcut(
                shortcut.shortcut.as_str(),
                move |app, _, event| {
                    if event.state == ShortcutState::Pressed {
                        let _ = app.emit("global-shortcut-triggered", action.clone());
                    }
                },
            ) {
                return Err(format!("{} 注册失败：{}", shortcut.shortcut, error));
            }
            registry
                .0
                .lock()
                .map_err(|error| error.to_string())?
                .insert(shortcut.action.clone(), shortcut.shortcut.clone());
        }
        db::save_shortcut(&*lock(&database)?, shortcut).map_err(|error| error.to_string())?;
    }
    Ok(shortcuts)
}

#[tauri::command]
pub fn list_shortcuts(state: State<'_, DbState>) -> Result<Vec<ShortcutDefinition>, String> {
    db::list_shortcuts(&*lock(&state)?).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn detect_shortcut_conflict(
    shortcut: String,
    action: Option<String>,
    registry: State<'_, ShortcutRegistry>,
) -> Result<Option<String>, String> {
    shortcut_conflict(&registry, &shortcut, action.as_deref())
}

fn shortcut_conflict(
    registry: &ShortcutRegistry,
    shortcut: &str,
    action: Option<&str>,
) -> Result<Option<String>, String> {
    let normalized = shortcut.trim().to_lowercase();
    if normalized.is_empty() {
        return Ok(None);
    }
    Ok(registry
        .0
        .lock()
        .map_err(|error| error.to_string())?
        .iter()
        .find(|(registered_action, registered_shortcut)| {
            registered_action.as_str() != action.unwrap_or_default()
                && registered_shortcut.trim().to_lowercase() == normalized
        })
        .map(|(registered_action, _)| registered_action.clone()))
}

#[tauri::command]
pub fn restore_default_shortcuts(
    app: AppHandle,
    registry: State<'_, ShortcutRegistry>,
    database: State<'_, DbState>,
) -> Result<Vec<ShortcutDefinition>, String> {
    let active_shortcuts = registry
        .0
        .lock()
        .map_err(|error| error.to_string())?
        .drain()
        .map(|(_, shortcut)| shortcut)
        .collect::<Vec<_>>();
    for shortcut in active_shortcuts {
        let _ = app.global_shortcut().unregister(shortcut.as_str());
    }
    db::clear_shortcuts(&*lock(&database)?).map_err(|error| error.to_string())?;
    let defaults = DEFAULT_SHORTCUTS
        .iter()
        .map(|(action, shortcut, enabled)| ShortcutDefinition {
            action: (*action).into(),
            shortcut: (*shortcut).into(),
            enabled: *enabled,
        })
        .collect::<Vec<_>>();
    register_shortcuts(app, defaults, registry, database)
}
#[tauri::command]
pub fn update_shortcut(
    app: AppHandle,
    shortcut: ShortcutDefinition,
    registry: State<'_, ShortcutRegistry>,
    database: State<'_, DbState>,
) -> Result<ShortcutDefinition, String> {
    if shortcut.enabled {
        if let Some(conflict) =
            shortcut_conflict(&registry, &shortcut.shortcut, Some(&shortcut.action))?
        {
            return Err(format!("快捷键已被动作 {} 使用", conflict));
        }
    }
    let previous = registry
        .0
        .lock()
        .map_err(|error| error.to_string())?
        .remove(&shortcut.action);
    if let Some(previous) = previous {
        let _ = app.global_shortcut().unregister(previous.as_str());
    }
    if shortcut.enabled {
        let action = shortcut.action.clone();
        app.global_shortcut()
            .on_shortcut(shortcut.shortcut.as_str(), move |app, _, event| {
                if event.state == ShortcutState::Pressed {
                    let _ = app.emit("global-shortcut-triggered", action.clone());
                }
            })
            .map_err(|error| format!("{} 注册失败：{}", shortcut.shortcut, error))?;
        registry
            .0
            .lock()
            .map_err(|error| error.to_string())?
            .insert(shortcut.action.clone(), shortcut.shortcut.clone());
    }
    db::save_shortcut(&*lock(&database)?, &shortcut).map_err(|error| error.to_string())?;
    Ok(shortcut)
}

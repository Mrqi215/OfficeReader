use crate::importer::{import_event, read_epub_file, read_import_file};
use crate::office::read_office_file;
use crate::TrayModeState;
use chrono::Utc;
use reader_core::backup;
use reader_core::db;
use reader_core::DbState;
use reader_core::{normalize_document, parse_txt};
use reader_core::{
    Book, Chapter, ChapterSummary, Note, ReaderSettings, ReadingPosition, SearchResult, Tag,
    WindowState,
};
use reader_platform::ReaderMode;
use rusqlite::params;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{image::Image, AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

#[derive(Debug, Serialize)]
pub struct ImportSummary {
    pub book: Book,
    pub chapter_count: usize,
}

#[derive(Default)]
pub struct ImportManager(pub Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>);

pub fn cancel_all_imports(imports: &ImportManager) {
    if let Ok(active) = imports.0.lock() {
        for token in active.values() {
            token.store(true, Ordering::Relaxed);
        }
    }
}

struct ImportCleanup {
    registry: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
    import_id: String,
}

impl Drop for ImportCleanup {
    fn drop(&mut self) {
        if let Ok(mut imports) = self.registry.lock() {
            imports.remove(&self.import_id);
        }
    }
}

fn resolve_import_id(value: Option<String>) -> String {
    value
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            format!(
                "import-{}",
                Utc::now().timestamp_nanos_opt().unwrap_or_default()
            )
        })
}

pub(crate) fn lock<'a>(
    state: &'a State<'_, DbState>,
) -> Result<std::sync::MutexGuard<'a, rusqlite::Connection>, String> {
    state.inner().0.lock().map_err(|error| error.to_string())
}

pub(crate) fn split_chapters(book_id: &str, content: &str, format: &str) -> Vec<Chapter> {
    parse_txt(book_id, &normalize_document(format, content))
}

pub(crate) fn import_format(path: &Path) -> Option<&'static str> {
    match path
        .extension()
        .and_then(|extension| extension.to_str())?
        .to_ascii_lowercase()
        .as_str()
    {
        "txt" => Some("txt"),
        "md" | "markdown" => Some("markdown"),
        "html" | "htm" => Some("html"),
        "epub" => Some("epub"),
        "docx" => Some("docx"),
        "xlsx" => Some("xlsx"),
        _ => None,
    }
}

#[tauri::command]
pub fn list_books(state: State<'_, DbState>) -> Result<Vec<Book>, String> {
    db::list_books(&*lock(&state)?).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn get_book(book_id: String, state: State<'_, DbState>) -> Result<Option<Book>, String> {
    db::get_book(&*lock(&state)?, &book_id).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn get_chapters(
    book_id: String,
    state: State<'_, DbState>,
) -> Result<Vec<ChapterSummary>, String> {
    db::chapter_summaries(&*lock(&state)?, &book_id).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn get_chapter_content(
    book_id: String,
    chapter_id: String,
    state: State<'_, DbState>,
) -> Result<Option<Chapter>, String> {
    db::chapter(&*lock(&state)?, &book_id, &chapter_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn search_library(
    query: String,
    limit: Option<u32>,
    book_id: Option<String>,
    state: State<'_, DbState>,
) -> Result<Vec<SearchResult>, String> {
    db::search_books_filtered(
        &*lock(&state)?,
        &query,
        limit.unwrap_or(30).clamp(1, 100) as usize,
        book_id.as_deref(),
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn list_favorite_books(state: State<'_, DbState>) -> Result<Vec<String>, String> {
    db::list_favorite_books(&*lock(&state)?).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn toggle_favorite(book_id: String, state: State<'_, DbState>) -> Result<bool, String> {
    db::toggle_favorite(&*lock(&state)?, &book_id).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn list_tags(state: State<'_, DbState>) -> Result<Vec<Tag>, String> {
    db::list_tags(&*lock(&state)?).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_book_tags(book_id: String, state: State<'_, DbState>) -> Result<Vec<Tag>, String> {
    db::get_book_tags(&*lock(&state)?, &book_id).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn set_book_tags(
    book_id: String,
    names: Vec<String>,
    state: State<'_, DbState>,
) -> Result<Vec<Tag>, String> {
    db::set_book_tags(&*lock(&state)?, &book_id, &names).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn list_notes(book_id: String, state: State<'_, DbState>) -> Result<Vec<Note>, String> {
    db::list_notes(&*lock(&state)?, &book_id).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn save_note(note: Note, state: State<'_, DbState>) -> Result<Note, String> {
    db::save_note(&*lock(&state)?, &note).map_err(|error| error.to_string())?;
    Ok(note)
}

#[tauri::command]
pub fn delete_note(note_id: String, state: State<'_, DbState>) -> Result<(), String> {
    db::delete_note(&*lock(&state)?, &note_id).map_err(|error| error.to_string())
}
#[tauri::command]
pub fn save_progress(position: ReadingPosition, state: State<'_, DbState>) -> Result<(), String> {
    db::save_progress(&*lock(&state)?, &position).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn get_progress(
    book_id: String,
    state: State<'_, DbState>,
) -> Result<Option<ReadingPosition>, String> {
    db::get_progress(&*lock(&state)?, &book_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_backup(state: State<'_, DbState>) -> Result<String, String> {
    let snapshot = backup::export(&*lock(&state)?).map_err(|error| error.to_string())?;
    serde_json::to_string_pretty(&snapshot).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn create_backup_file(
    destination_path: String,
    state: State<'_, DbState>,
) -> Result<(), String> {
    let snapshot = backup::export(&*lock(&state)?).map_err(|error| error.to_string())?;
    let content = serde_json::to_string_pretty(&snapshot).map_err(|error| error.to_string())?;
    std::fs::write(destination_path, content).map_err(|error| format!("无法写入备份文件：{error}"))
}

#[tauri::command]
pub fn restore_backup(
    backup_json: String,
    state: State<'_, DbState>,
    app: AppHandle,
) -> Result<(), String> {
    let snapshot =
        serde_json::from_str(&backup_json).map_err(|error| format!("备份文件格式无效：{error}"))?;
    backup::restore(&mut *lock(&state)?, snapshot).map_err(|error| error.to_string())?;
    let _ = app.emit("backup-restored", ());
    Ok(())
}

#[tauri::command]
pub fn restore_backup_file(
    source_path: String,
    state: State<'_, DbState>,
    app: AppHandle,
) -> Result<(), String> {
    let backup_json = std::fs::read_to_string(&source_path)
        .map_err(|error| format!("无法读取备份文件：{error}"))?;
    let snapshot =
        serde_json::from_str(&backup_json).map_err(|error| format!("备份文件格式无效：{error}"))?;
    backup::restore(&mut *lock(&state)?, snapshot).map_err(|error| error.to_string())?;
    let _ = app.emit("backup-restored", ());
    Ok(())
}

#[tauri::command]
pub fn cancel_import(import_id: String, imports: State<'_, ImportManager>) -> Result<bool, String> {
    let token = imports
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .get(&import_id)
        .cloned();
    if let Some(token) = token {
        token.store(true, Ordering::Relaxed);
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
pub fn finalize_exit(app: AppHandle, imports: State<'_, ImportManager>) -> Result<(), String> {
    cancel_all_imports(&imports);
    if let Some(window) = app.get_webview_window("main") {
        crate::persist_webview_window_state(&window);
    }
    let _ = app.global_shortcut().unregister_all();
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub fn set_reader_mode(
    mode: String,
    state: State<'_, DbState>,
    app: AppHandle,
) -> Result<String, String> {
    let platform_mode = match mode.as_str() {
        "word" => ReaderMode::Word,
        "excel" => ReaderMode::Excel,
        _ => return Err("reader mode must be word or excel".into()),
    };
    let connection = lock(&state)?;
    let mut settings = db::get_settings(&connection).map_err(|e| e.to_string())?;
    settings.reader_mode = mode.clone();
    db::save_settings(&connection, &settings).map_err(|e| e.to_string())?;
    drop(connection);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_title(platform_mode.window_title());
        let icon_bytes = if platform_mode == ReaderMode::Word {
            include_bytes!("../icons/modes/word-512.png").as_slice()
        } else {
            include_bytes!("../icons/modes/excel-512.png").as_slice()
        };
        if let Ok(icon) = Image::from_bytes(icon_bytes) {
            let _ = window.set_icon(icon.clone());
            if let Some(tray) = app.tray_by_id("main-tray") {
                let _ = tray.set_icon(Some(icon));
            }
        }
    }
    if let Some(tray) = app.try_state::<TrayModeState>() {
        let label = if mode == "word" {
            "当前模式：Word"
        } else {
            "当前模式：Excel"
        };
        let target = if mode == "word" {
            "切换到 Excel 模式"
        } else {
            "切换到 Word 模式"
        };
        let _ = tray.current.set_text(label);
        let _ = tray.switch.set_text(target);
    }
    let _ = app.emit("mode-changed", mode.clone());
    Ok(mode)
}
#[tauri::command]
pub fn get_reader_mode(state: State<'_, DbState>) -> Result<String, String> {
    Ok(db::get_settings(&*lock(&state)?)
        .map_err(|e| e.to_string())?
        .reader_mode)
}

#[tauri::command]
pub fn get_settings(state: State<'_, DbState>) -> Result<ReaderSettings, String> {
    db::get_settings(&*lock(&state)?).map_err(|error| error.to_string())
}
#[tauri::command]
pub fn update_settings(
    settings: ReaderSettings,
    state: State<'_, DbState>,
    app: AppHandle,
) -> Result<ReaderSettings, String> {
    let connection = lock(&state)?;
    let current = db::get_settings(&connection).map_err(|e| e.to_string())?;
    let mut next = settings;
    next.window_x = current.window_x;
    next.window_y = current.window_y;
    next.window_width = current.window_width;
    next.window_height = current.window_height;
    next.window_maximized = current.window_maximized;
    db::save_settings(&connection, &next).map_err(|e| e.to_string())?;
    drop(connection);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_always_on_top(next.always_on_top);
        if let Some(mode) = match next.reader_mode.as_str() {
            "word" => Some(ReaderMode::Word),
            "excel" => Some(ReaderMode::Excel),
            _ => None,
        } {
            let _ = window.set_title(mode.window_title());
            let icon_bytes = if mode == ReaderMode::Word {
                include_bytes!("../icons/modes/word-512.png").as_slice()
            } else {
                include_bytes!("../icons/modes/excel-512.png").as_slice()
            };
            if let Ok(icon) = Image::from_bytes(icon_bytes) {
                let _ = window.set_icon(icon.clone());
                if let Some(tray) = app.tray_by_id("main-tray") {
                    let _ = tray.set_icon(Some(icon));
                }
            }
        }
    }
    let mode = next.reader_mode.as_str();
    if let Some(tray) = app.try_state::<TrayModeState>() {
        let _ = tray.current.set_text(if mode == "excel" {
            "当前模式：Excel"
        } else {
            "当前模式：Word"
        });
        let _ = tray.switch.set_text(if mode == "excel" {
            "切换到 Word 模式"
        } else {
            "切换到 Excel 模式"
        });
    }
    let _ = app.emit("mode-changed", mode.to_string());
    Ok(next)
}

#[tauri::command]
pub async fn import_book(
    source_path: String,
    title: Option<String>,
    author: Option<String>,
    import_id: Option<String>,
    duplicate_action: Option<String>,
    encoding: Option<String>,
    app: AppHandle,
    state: State<'_, DbState>,
    imports: State<'_, ImportManager>,
) -> Result<ImportSummary, String> {
    let import_id = resolve_import_id(import_id);
    let cancel = Arc::new(AtomicBool::new(false));
    imports
        .0
        .lock()
        .map_err(|e| e.to_string())?
        .insert(import_id.clone(), cancel.clone());
    let _cleanup = ImportCleanup {
        registry: imports.0.clone(),
        import_id: import_id.clone(),
    };
    import_event(&app, "book-import-started", &import_id, 0, "正在读取文件");
    let path = Path::new(&source_path);
    let format = import_format(path)
        .ok_or_else(|| "支持 TXT、Markdown、HTML、EPUB、DOCX 和 XLSX 文件".to_string())?
        .to_string();
    let read_path = source_path.clone();
    let read_cancel = cancel.clone();
    let read_app = app.clone();
    let read_import_id = import_id.clone();
    let read_encoding = encoding.unwrap_or_else(|| "utf-8".into());
    let read_format = format.clone();
    let read_result = tauri::async_runtime::spawn_blocking(move || {
        if read_format == "epub" {
            read_epub_file(
                Path::new(&read_path),
                &read_cancel,
                &read_app,
                &read_import_id,
            )
        } else if read_format == "docx" || read_format == "xlsx" {
            read_office_file(Path::new(&read_path), &read_format, &read_cancel)
        } else {
            read_import_file(
                Path::new(&read_path),
                &read_cancel,
                &read_app,
                &read_import_id,
                &read_encoding,
            )
        }
    })
    .await
    .map_err(|error| error.to_string())?;
    let content = match read_result {
        Ok(content) => content,
        Err(error) => {
            if cancel.load(Ordering::Relaxed) {
                import_event(&app, "book-import-cancelled", &import_id, 0, "导入已取消");
            } else {
                import_event(&app, "book-import-failed", &import_id, 0, &error);
            }
            return Err(error);
        }
    };
    let duplicate = db::list_books(&*lock(&state)?)
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|book| {
            book.source_path == source_path
                || book
                    .title
                    .eq_ignore_ascii_case(title.as_deref().unwrap_or_else(|| {
                        path.file_stem()
                            .and_then(|name| name.to_str())
                            .unwrap_or("未命名书籍")
                    }))
        });
    if duplicate.is_some() && duplicate_action.is_none() {
        return Err("检测到可能重复的书籍，请选择更新原书或作为新书导入".into());
    }
    if duplicate_action.as_deref() == Some("cancel") {
        import_event(&app, "book-import-cancelled", &import_id, 0, "导入已取消");
        return Err("导入已取消".into());
    }
    let book_id = if duplicate_action.as_deref() == Some("update") {
        duplicate
            .as_ref()
            .map(|book| book.id.clone())
            .unwrap_or_else(|| {
                format!(
                    "book-{}",
                    Utc::now().timestamp_nanos_opt().unwrap_or_default()
                )
            })
    } else {
        format!(
            "book-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        )
    };
    let now = Utc::now().to_rfc3339();
    import_event(&app, "book-import-progress", &import_id, 82, "正在识别章节");
    let chapter_content = content.clone();
    let chapter_book_id = book_id.clone();
    let chapter_cancel = cancel.clone();
    let chapter_format = format.clone();
    let chapters = tauri::async_runtime::spawn_blocking(move || {
        if chapter_cancel.load(Ordering::Relaxed) {
            return Err("导入已取消".to_string());
        }
        Ok(split_chapters(
            &chapter_book_id,
            &chapter_content,
            &chapter_format,
        ))
    })
    .await
    .map_err(|error| error.to_string())??;
    if cancel.load(Ordering::Relaxed) {
        import_event(&app, "book-import-cancelled", &import_id, 0, "导入已取消");
        return Err("导入已取消".into());
    }
    let book = Book {
        id: book_id,
        title: title
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| {
                path.file_stem()
                    .and_then(|name| name.to_str())
                    .unwrap_or("未命名书籍")
                    .into()
            }),
        author,
        source_type: format,
        source_path,
        cover_path: None,
        total_chars: content.chars().count() as i64,
        current_percent: 0.0,
        created_at: now.clone(),
        updated_at: now,
        last_opened_at: None,
    };
    import_event(&app, "book-import-progress", &import_id, 92, "正在保存书籍");
    let write_app = app.clone();
    let write_import_id = import_id.clone();
    let write_book = book.clone();
    let write_chapters = chapters.clone();
    let write_cancel = cancel.clone();
    let update_existing = duplicate_action.as_deref() == Some("update") && duplicate.is_some();
    tauri::async_runtime::spawn_blocking(move || {
        if write_cancel.load(Ordering::Relaxed) {
            return Err("导入已取消".to_string());
        }
        let database = write_app.state::<DbState>();
        let mut connection = database.0.lock().map_err(|error| error.to_string())?;
        let transaction = connection.transaction().map_err(|error| error.to_string())?;
        if update_existing {
            db::remove_book_search_index(&transaction, &write_book.id)
                .map_err(|error| error.to_string())?;
            transaction
                .execute("DELETE FROM chapters WHERE book_id = ?1", [&write_book.id])
                .map_err(|error| error.to_string())?;
            transaction
                .execute("UPDATE books SET title=?2,author=?3,source_type=?4,source_path=?5,cover_path=?6,total_chars=?7,updated_at=?8 WHERE id=?1", params![write_book.id, write_book.title, write_book.author, write_book.source_type, write_book.source_path, write_book.cover_path, write_book.total_chars, write_book.updated_at])
                .map_err(|error| error.to_string())?;
        } else {
            transaction
                .execute("INSERT INTO books (id,title,author,source_type,source_path,cover_path,total_chars,current_percent,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,0,?8,?8)", params![write_book.id, write_book.title, write_book.author, write_book.source_type, write_book.source_path, write_book.cover_path, write_book.total_chars, write_book.created_at])
                .map_err(|error| error.to_string())?;
        }
        for (index, chapter) in write_chapters.iter().enumerate() {
            if write_cancel.load(Ordering::Relaxed) {
                return Err("导入已取消".to_string());
            }
            transaction
                .execute("INSERT INTO chapters (id,book_id,chapter_index,title,content,start_offset,end_offset) VALUES (?1,?2,?3,?4,?5,?6,?7)", params![chapter.id, chapter.book_id, chapter.chapter_index, chapter.title, chapter.content, chapter.start_offset, chapter.end_offset])
                .map_err(|error| error.to_string())?;
            db::index_chapter(&transaction, chapter).map_err(|error| error.to_string())?;
            if index % 64 == 0 {
                let progress = 92_u8.saturating_add(((index + 1) * 7 / write_chapters.len().max(1)) as u8);
                import_event(&write_app, "book-import-progress", &write_import_id, progress.min(99), "正在写入章节");
            }
        }
        if write_cancel.load(Ordering::Relaxed) {
            return Err("导入已取消".to_string());
        }
        transaction.commit().map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())??;
    import_event(&app, "book-import-finished", &import_id, 100, "导入完成");
    Ok(ImportSummary {
        book,
        chapter_count: chapters.len(),
    })
}

#[tauri::command]
pub fn delete_book(book_id: String, state: State<'_, DbState>) -> Result<(), String> {
    let connection = lock(&state)?;
    db::remove_book_search_index(&connection, &book_id).map_err(|e| e.to_string())?;
    connection
        .execute("DELETE FROM books WHERE id = ?1", [&book_id])
        .map_err(|e| e.to_string())?;
    Ok(())
}
#[tauri::command]
pub fn rename_book(
    book_id: String,
    title: String,
    state: State<'_, DbState>,
) -> Result<(), String> {
    lock(&state)?
        .execute(
            "UPDATE books SET title = ?2, updated_at = ?3 WHERE id = ?1",
            params![book_id, title.trim(), Utc::now().to_rfc3339()],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}
#[tauri::command]
pub fn toggle_window(app: AppHandle) -> Result<bool, String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_string())?;
    if window.is_visible().map_err(|e| e.to_string())? {
        window.hide().map_err(|e| e.to_string())?;
        Ok(false)
    } else {
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
        Ok(true)
    }
}
#[tauri::command]
pub fn set_window_state(
    window_state: WindowState,
    state: State<'_, DbState>,
    app: AppHandle,
) -> Result<(), String> {
    let connection = lock(&state)?;
    let mut settings = db::get_settings(&connection).map_err(|e| e.to_string())?;
    settings.reader_mode = window_state.reader_mode;
    settings.compact_mode = window_state.compact_mode;
    settings.always_on_top = window_state.always_on_top;
    settings.window_x = window_state.x;
    settings.window_y = window_state.y;
    settings.window_width = window_state.width;
    settings.window_height = window_state.height;
    settings.window_maximized = window_state.maximized;
    db::save_settings(&connection, &settings).map_err(|e| e.to_string())?;
    drop(connection);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_always_on_top(window_state.always_on_top);
        if let (Some(x), Some(y)) = (window_state.x, window_state.y) {
            let _ = window.set_position(PhysicalPosition::new(x, y));
        }
        let _ = window.set_size(PhysicalSize::new(window_state.width, window_state.height));
        if window_state.maximized {
            let _ = window.maximize();
        } else {
            let _ = window.unmaximize();
        }
    }
    Ok(())
}

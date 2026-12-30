use crate::commands::{import_format, lock, split_chapters};
use crate::office::read_office_file;
use reader_core::db;
use reader_core::{Book, DbState};
use serde::Serialize;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use tauri::State;

#[derive(Debug, Serialize)]
pub struct DuplicateBook {
    pub book: Book,
    pub reasons: Vec<String>,
}

#[tauri::command]
pub async fn find_duplicate_books(
    source_path: String,
    title: Option<String>,
    author: Option<String>,
    state: State<'_, DbState>,
) -> Result<Vec<DuplicateBook>, String> {
    let title = title.unwrap_or_default().trim().to_lowercase();
    let author = author.unwrap_or_default().trim().to_lowercase();
    let duplicate_check_path = source_path.clone();
    let incoming_chapter_count = tauri::async_runtime::spawn_blocking(move || {
        let format = import_format(Path::new(&duplicate_check_path)).unwrap_or("txt");
        let content = if matches!(format, "docx" | "xlsx") {
            let cancel = AtomicBool::new(false);
            read_office_file(Path::new(&duplicate_check_path), format, &cancel).ok()
        } else {
            std::fs::read_to_string(duplicate_check_path).ok()
        };
        content.map(|content| split_chapters("duplicate-check", &content, format).len())
    })
    .await
    .map_err(|error| error.to_string())?;
    let connection = lock(&state)?;
    let books = db::list_books(&*connection).map_err(|error| error.to_string())?;
    Ok(books
        .into_iter()
        .filter_map(|book| {
            let mut reasons = Vec::new();
            if book.source_path == source_path {
                reasons.push("文件路径相同".into());
            }
            if !title.is_empty() && book.title.to_lowercase() == title {
                reasons.push("书名相同".into());
            }
            if !author.is_empty()
                && book.author.as_deref().unwrap_or_default().to_lowercase() == author
            {
                reasons.push("作者相同".into());
            }
            if let Some(incoming_chapter_count) = incoming_chapter_count {
                let existing_chapter_count: i64 = connection
                    .query_row(
                        "SELECT COUNT(*) FROM chapters WHERE book_id = ?1",
                        [&book.id],
                        |row| row.get(0),
                    )
                    .unwrap_or_default();
                if existing_chapter_count == incoming_chapter_count as i64 {
                    reasons.push("章节数量相同".into());
                }
            }
            if reasons.is_empty() {
                None
            } else {
                Some(DuplicateBook { book, reasons })
            }
        })
        .collect())
}

use crate::commands::lock;
use crate::office::write_office_file;
use reader_core::db;
use reader_core::DbState;
use std::path::Path;
use tauri::State;

#[tauri::command]
pub fn export_book_office(
    book_id: String,
    format: String,
    destination_path: String,
    state: State<'_, DbState>,
) -> Result<(), String> {
    let format = format.trim().to_ascii_lowercase();
    if format != "docx" && format != "xlsx" {
        return Err("导出格式必须是 DOCX 或 XLSX".into());
    }
    let connection = lock(&state)?;
    let book = db::get_book(&connection, &book_id)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "书籍不存在".to_string())?;
    let chapters = db::chapter_summaries(&connection, &book_id)
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter_map(|summary| db::chapter(&connection, &book_id, &summary.id).transpose())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    write_office_file(
        Path::new(&destination_path),
        &format,
        &book.title,
        &chapters,
    )
}

use reader_core::{QimaoClient, SourceCatalogEntry, SourceChapter, SourceSearchBook};

fn client() -> Result<QimaoClient, String> {
    QimaoClient::new().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn source_catalog() -> Result<Vec<SourceCatalogEntry>, String> {
    client()?.catalog().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn source_search(query: String, page: Option<u32>) -> Result<Vec<SourceSearchBook>, String> {
    client()?
        .search(&query, page)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn source_chapters(book_id: String) -> Result<Vec<SourceChapter>, String> {
    client()?
        .chapters(&book_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn source_chapter_content(book_id: String, chapter_id: String) -> Result<String, String> {
    client()?
        .chapter_content(&book_id, &chapter_id)
        .map_err(|error| error.to_string())
}

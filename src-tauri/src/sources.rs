use reader_core::{CoreError, QimaoClient, SourceCatalogEntry, SourceChapter, SourceSearchBook};

use std::{io::Read, path::PathBuf, time::Duration};
use tauri_plugin_fs::FsExt;

// Only files granted by a native drop or file picker may cross the IPC boundary.
#[tauri::command]
pub async fn read_source_json(
    app: tauri::AppHandle,
    source_path: PathBuf,
) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        const MAX_BYTES: u64 = 16 * 1024 * 1024;
        if !source_path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            || !app.fs_scope().is_allowed(&source_path)
            || !source_path.is_file()
        {
            return Err("请选择或拖入 JSON 书源文件".to_string());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(source_path)
            .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|error| format!("无法读取书源文件：{error}"))?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("书源文件不能超过 16 MB".into());
        }
        Ok(tauri::ipc::Response::new(bytes))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NetworkMode {
    Auto,
    Direct,
    System,
}

// Auto uses the direct connection for Qimao and system settings for GitHub.
// Keep explicit system mode separate: never bypass a configured proxy on failure.
fn use_direct(mode: Option<NetworkMode>, catalog: bool) -> bool {
    match mode.unwrap_or(NetworkMode::Auto) {
        NetworkMode::Auto => !catalog,
        NetworkMode::Direct => true,
        NetworkMode::System => false,
    }
}

async fn source_request<T: Send + 'static>(
    direct: bool,
    request: impl FnOnce(&QimaoClient) -> Result<T, CoreError> + Send + 'static,
) -> Result<T, String> {
    let worker = tauri::async_runtime::spawn_blocking(move || {
        if !direct {
            return request(&QimaoClient::new()?);
        }
        // Share the connection pool across chapter downloads.
        static DIRECT: std::sync::OnceLock<QimaoClient> = std::sync::OnceLock::new();
        if DIRECT.get().is_none() {
            let _ = DIRECT.set(QimaoClient::direct()?);
        }
        request(DIRECT.get().expect("direct client initialized"))
    });
    tokio::time::timeout(Duration::from_secs(14), worker)
        .await
        .map_err(|_| "书源请求超时，请检查网络后重试".to_string())?
        .map_err(|error| format!("书源任务执行失败：{error}"))?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn source_catalog(mode: Option<NetworkMode>) -> Result<Vec<SourceCatalogEntry>, String> {
    source_request(use_direct(mode, true), QimaoClient::catalog).await
}

#[tauri::command]
pub async fn source_search(
    query: String,
    page: Option<u32>,
    mode: Option<NetworkMode>,
) -> Result<Vec<SourceSearchBook>, String> {
    source_request(use_direct(mode, false), move |client| {
        client.search(&query, page)
    })
    .await
}

#[tauri::command]
pub async fn source_chapters(
    book_id: String,
    mode: Option<NetworkMode>,
) -> Result<Vec<SourceChapter>, String> {
    source_request(use_direct(mode, false), move |client| {
        client.chapters(&book_id)
    })
    .await
}

#[tauri::command]
pub async fn source_chapter_content(
    book_id: String,
    chapter_id: String,
    mode: Option<NetworkMode>,
) -> Result<String, String> {
    source_request(use_direct(mode, false), move |client| {
        client.chapter_content(&book_id, &chapter_id)
    })
    .await
}

fn probe_error(step: &str, error: CoreError) -> CoreError {
    let reason = match error {
        CoreError::Source(reason) => reason,
        other => other.to_string(),
    };
    CoreError::Source(format!("{step}失败：{reason}"))
}

// Probe the actual adapter, never an arbitrary URL from an imported JSON file.
#[tauri::command]
pub async fn source_probe(mode: Option<NetworkMode>) -> Result<u64, String> {
    let start = std::time::Instant::now();
    source_request(use_direct(mode, false), move |client| {
        let books = client
            .search("盖世神医", Some(1))
            .map_err(|e| probe_error("搜索", e))?;
        let book = books
            .iter()
            .find(|book| !book.id.is_empty())
            .ok_or_else(|| CoreError::Source("未找到检测用书籍".into()))?;
        let chapters = client
            .chapters(&book.id)
            .map_err(|e| probe_error("目录读取", e))?;
        let chapter = chapters
            .first()
            .ok_or_else(|| CoreError::Source("目录为空".into()))?;
        let content = client
            .chapter_content(&book.id, &chapter.id)
            .map_err(|e| probe_error("正文读取", e))?;
        if content.trim().is_empty() {
            return Err(CoreError::Source("正文为空".into()));
        }
        Ok(start.elapsed().as_millis() as u64)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_modes_cover_catalog_and_reading() {
        for catalog in [true, false] {
            assert!(use_direct(Some(NetworkMode::Direct), catalog));
            assert!(!use_direct(Some(NetworkMode::System), catalog));
            assert_eq!(use_direct(None, catalog), !catalog);
            assert_eq!(use_direct(Some(NetworkMode::Auto), catalog), !catalog);
        }
    }
}

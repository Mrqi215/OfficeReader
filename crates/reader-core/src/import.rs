use crate::{parse_txt, Book, Chapter, CoreError};
use chrono::Utc;
use encoding_rs::GB18030;
use std::path::Path;

/// Decode a TXT file using UTF-8 first, then GB18030 for common Chinese novels.
pub fn decode_txt(bytes: &[u8]) -> Result<String, CoreError> {
    if let Ok(content) = String::from_utf8(bytes.to_vec()) {
        return Ok(content);
    }
    let (content, _, had_errors) = GB18030.decode(bytes);
    if had_errors {
        Err(CoreError::Encoding("请使用 UTF-8 或 GB18030 编码".into()))
    } else {
        Ok(content.into_owned())
    }
}

/// Read a TXT file and build the domain book and chapter records.
/// Database insertion remains a separate transaction in `reader_core::db`.
pub fn import_txt(path: &Path) -> Result<(Book, Vec<Chapter>), CoreError> {
    let bytes = std::fs::read(path)?;
    let content = decode_txt(&bytes)?;
    let book_id = format!(
        "book-{}",
        Utc::now().timestamp_nanos_opt().unwrap_or_default()
    );
    let chapters = parse_txt(&book_id, &content);
    let now = Utc::now().to_rfc3339();
    let title = path
        .file_stem()
        .and_then(|value| value.to_str())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("未命名书籍")
        .to_string();
    let book = Book {
        id: book_id,
        title,
        author: None,
        source_type: "txt".into(),
        source_path: path.to_string_lossy().into_owned(),
        cover_path: None,
        total_chars: content.chars().count() as i64,
        current_percent: 0.0,
        created_at: now.clone(),
        updated_at: now,
        last_opened_at: None,
    };
    Ok((book, chapters))
}

#[cfg(test)]
mod tests {
    use super::{decode_txt, import_txt};
    use std::fs::{remove_file, write};

    #[test]
    fn decodes_utf8_and_gb18030_txt() {
        assert_eq!(decode_txt("第一章".as_bytes()).expect("utf8"), "第一章");
        let (encoded, _, _) = encoding_rs::GB18030.encode("第一章");
        assert_eq!(decode_txt(&encoded).expect("gb18030"), "第一章");
    }

    #[test]
    fn imports_txt_metadata_and_chapters() {
        let path = std::env::temp_dir().join(format!(
            "reader-core-import-{}-{}.txt",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        let expected_title = path
            .file_stem()
            .and_then(|value| value.to_str())
            .expect("title")
            .to_string();
        write(&path, "第一章 开始\n正文内容\n\n第二章 继续\n下一段").expect("fixture");
        let (book, chapters) = import_txt(&path).expect("import");
        assert_eq!(book.source_type, "txt");
        assert_eq!(book.title, expected_title);
        assert_eq!(chapters.len(), 2);
        assert_eq!(chapters[0].title, "第一章 开始");
        remove_file(path).expect("cleanup");
    }
}

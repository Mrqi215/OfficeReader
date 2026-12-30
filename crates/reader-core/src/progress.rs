use crate::{Chapter, ReadingPosition};
use chrono::Utc;

/// Split chapter text using the same paragraph boundaries used by the readers.
pub fn chapter_paragraphs(content: &str) -> Vec<&str> {
    content
        .split(|character| character == '\n' || character == '\r')
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .collect()
}

/// Build a persisted reading position from a visible paragraph index.
pub fn reading_position_at(
    book_id: &str,
    chapter: &Chapter,
    paragraph_index: usize,
) -> ReadingPosition {
    let paragraphs = chapter_paragraphs(&chapter.content);
    let paragraph_index = paragraph_index.min(paragraphs.len().saturating_sub(1));
    let percent = if paragraphs.len() <= 1 {
        0.0
    } else {
        paragraph_index as f64 / (paragraphs.len() - 1) as f64 * 100.0
    };
    ReadingPosition {
        book_id: book_id.to_string(),
        chapter_id: chapter.id.clone(),
        paragraph_index: paragraph_index as i64,
        char_offset: chapter
            .content
            .lines()
            .take(paragraph_index)
            .map(|line| line.len() + 1)
            .sum::<usize>() as i64,
        percent,
        last_read_text: paragraphs
            .get(paragraph_index)
            .map(|text| (*text).to_string()),
        updated_at: Utc::now().to_rfc3339(),
    }
}

#[cfg(test)]
mod tests {
    use super::{chapter_paragraphs, reading_position_at};
    use crate::Chapter;

    #[test]
    fn splits_paragraphs_and_calculates_progress() {
        let chapter = Chapter {
            id: "chapter-1".into(),
            book_id: "book-1".into(),
            chapter_index: 0,
            title: "第一章".into(),
            content: "第一段\n\n第二段\r第三段".into(),
            start_offset: 0,
            end_offset: 20,
        };
        assert_eq!(
            chapter_paragraphs(&chapter.content),
            ["第一段", "第二段", "第三段"]
        );
        let position = reading_position_at("book-1", &chapter, 1);
        assert_eq!(position.paragraph_index, 1);
        assert_eq!(position.percent, 50.0);
        assert_eq!(position.last_read_text.as_deref(), Some("第二段"));
    }
}

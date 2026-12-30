use crate::models::Chapter;
use ammonia::Builder as HtmlSanitizer;
use pulldown_cmark::{html, Options, Parser};
use std::collections::HashSet;

fn is_chapter_heading(line: &str) -> bool {
    let text = line.trim();
    if text.is_empty() || text.chars().count() > 80 {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    lower.starts_with("chapter ")
        || text.starts_with('第')
        || text.starts_with("卷")
        || text
            .chars()
            .take_while(|character| character.is_ascii_digit())
            .count()
            > 0
            && text
                .chars()
                .any(|character| character == '、' || character == '.' || character == '．')
}

pub fn parse_txt(book_id: &str, content: &str) -> Vec<Chapter> {
    let normalized = content.replace("\r\n", "\n").replace('\r', "\n");
    let mut headings = Vec::new();
    let mut offset = 0usize;
    for line in normalized.split_inclusive('\n') {
        let title = line.trim();
        if is_chapter_heading(title) {
            headings.push((offset, title.to_string()));
        }
        offset += line.len();
    }
    if headings.is_empty() {
        return vec![Chapter {
            id: format!("{book_id}-0"),
            book_id: book_id.to_string(),
            chapter_index: 0,
            title: "正文".into(),
            content: normalized.clone(),
            start_offset: 0,
            end_offset: normalized.len() as i64,
        }];
    }
    if headings[0].0 > 0 {
        headings.insert(0, (0, "序章".into()));
    }
    headings
        .iter()
        .enumerate()
        .map(|(index, (start, title))| {
            let end = headings
                .get(index + 1)
                .map(|next| next.0)
                .unwrap_or(normalized.len());
            Chapter {
                id: format!("{book_id}-{index}"),
                book_id: book_id.to_string(),
                chapter_index: index as i64,
                title: title.trim().to_string(),
                content: normalized[*start..end].trim().to_string(),
                start_offset: *start as i64,
                end_offset: end as i64,
            }
        })
        .collect()
}

fn sanitized_html_to_text(content: &str) -> String {
    let mut sanitizer = HtmlSanitizer::default();
    sanitizer.url_schemes(HashSet::from(["http", "https"]));
    let clean = sanitizer.clean(content).to_string();
    let structural = clean
        .replace("</h1>", "</h1>\n\n")
        .replace("</h2>", "</h2>\n\n")
        .replace("</h3>", "</h3>\n\n")
        .replace("</h4>", "</h4>\n\n")
        .replace("</h5>", "</h5>\n\n")
        .replace("</h6>", "</h6>\n\n")
        .replace("</p>", "</p>\n\n")
        .replace("</li>", "</li>\n")
        .replace("<br>", "<br>\n");
    let text = html2text::from_read(structural.as_bytes(), 10_000)
        .unwrap_or_default()
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .trim()
        .to_string();
    text.lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed
                .chars()
                .all(|character| character == '=' || character == '-' || character == '_')
                && trimmed.len() > 2
            {
                return None;
            }
            let heading = trimmed.trim_start_matches('#').trim();
            Some(heading.to_string())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn normalize_document(format: &str, content: &str) -> String {
    match format.to_ascii_lowercase().as_str() {
        "md" | "markdown" => {
            let mut html = String::new();
            html::push_html(&mut html, Parser::new_ext(content, Options::all()));
            sanitized_html_to_text(&html)
        }
        "html" | "htm" => sanitized_html_to_text(content),
        _ => content.replace("\r\n", "\n").replace('\r', "\n"),
    }
}

pub fn parse_markdown(book_id: &str, content: &str) -> Vec<Chapter> {
    parse_txt(book_id, &normalize_document("markdown", content))
}

pub fn parse_html(book_id: &str, content: &str) -> Vec<Chapter> {
    parse_txt(book_id, &normalize_document("html", content))
}

#[cfg(test)]
mod tests {
    use super::{parse_html, parse_markdown, parse_txt};

    #[test]
    fn parses_chinese_and_english_headings() {
        let chapters = parse_txt("book", "序言\n\n第一章 开始\n正文\n\nChapter 2\nMore");
        assert_eq!(chapters.len(), 3);
        assert_eq!(chapters[1].title, "第一章 开始");
        assert_eq!(chapters[2].title, "Chapter 2");
    }

    #[test]
    fn converts_markdown_headings_and_links_to_plain_text() {
        let chapters = parse_markdown(
            "book",
            "# 第一章 开始\n\n正文 **加粗** [链接](javascript:alert(1))",
        );
        assert_eq!(chapters.len(), 1);
        assert_eq!(chapters[0].title, "第一章 开始");
        assert!(chapters[0].content.contains("正文"));
        assert!(chapters[0].content.contains("链接"));
        assert!(!chapters[0].content.contains("javascript:"));
    }

    #[test]
    fn removes_html_scripts_events_and_dangerous_urls() {
        let chapters = parse_html(
            "book",
            "<h1>第一章 开始</h1><p onclick=\"alert(1)\">正文</p><script>alert(2)</script><a href=\"javascript:bad()\">链接</a>",
        );
        assert_eq!(chapters.len(), 1);
        assert_eq!(chapters[0].title, "第一章 开始");
        assert!(chapters[0].content.contains("正文"));
        assert!(chapters[0].content.contains("链接"));
        assert!(!chapters[0].content.contains("alert"));
        assert!(!chapters[0].content.contains("javascript:"));
    }
}

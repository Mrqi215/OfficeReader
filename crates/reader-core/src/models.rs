use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Book {
    pub id: String,
    pub title: String,
    pub author: Option<String>,
    pub source_type: String,
    pub source_path: String,
    pub cover_path: Option<String>,
    pub total_chars: i64,
    pub current_percent: f64,
    pub created_at: String,
    pub updated_at: String,
    pub last_opened_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chapter {
    pub id: String,
    pub book_id: String,
    pub chapter_index: i64,
    pub title: String,
    pub content: String,
    pub start_offset: i64,
    pub end_offset: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChapterSummary {
    pub id: String,
    pub book_id: String,
    pub chapter_index: i64,
    pub title: String,
    pub start_offset: i64,
    pub end_offset: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub book_id: String,
    pub book_title: String,
    pub chapter_id: String,
    pub chapter_index: i64,
    pub chapter_title: String,
    pub excerpt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tag {
    pub id: String,
    pub name: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookTag {
    pub book_id: String,
    pub tag_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub book_id: String,
    #[serde(default)]
    pub chapter_id: Option<String>,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub paragraph_index: Option<i64>,
    #[serde(default)]
    pub char_offset: Option<i64>,
    #[serde(default)]
    pub quote: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadingPosition {
    pub book_id: String,
    pub chapter_id: String,
    pub paragraph_index: i64,
    pub char_offset: i64,
    pub percent: f64,
    pub last_read_text: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ReaderSettings {
    pub reader_mode: String,
    pub color_theme: String,
    pub font_scale: String,
    pub compact_mode: bool,
    pub always_on_top: bool,
    pub reading_width: u32,
    pub close_to_tray: bool,
    pub auto_save: bool,
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
    pub window_width: u32,
    pub window_height: u32,
    pub window_maximized: bool,
}

impl Default for ReaderSettings {
    fn default() -> Self {
        Self {
            reader_mode: "word".into(),
            color_theme: "light".into(),
            font_scale: "medium".into(),
            compact_mode: false,
            always_on_top: false,
            reading_width: 760,
            close_to_tray: true,
            auto_save: true,
            window_x: None,
            window_y: None,
            window_width: 1280,
            window_height: 820,
            window_maximized: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutDefinition {
    pub action: String,
    pub shortcut: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowState {
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
    pub always_on_top: bool,
    pub reader_mode: String,
    pub compact_mode: bool,
}

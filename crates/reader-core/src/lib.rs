pub mod backup;
pub mod db;
pub mod error;
pub mod import;
pub mod models;
pub mod parser;
pub mod progress;
pub mod settings;
pub mod sources;

pub use db::DbState;
pub use error::CoreError;
pub use import::{decode_txt, import_txt};
pub use models::*;
pub use parser::{normalize_document, parse_html, parse_markdown, parse_txt};
pub use progress::{chapter_paragraphs, reading_position_at};
pub use settings::{apply_display_settings, font_scale_name, font_scale_percent};
pub use sources::{
    decrypt_qimao_content, qimao_headers, signed_query, QimaoClient, SourceCatalogEntry,
    SourceChapter, SourceSearchBook,
};

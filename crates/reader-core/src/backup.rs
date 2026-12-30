use crate::db;
use crate::models::{
    Book, BookTag, Note, ReaderSettings, ReadingPosition, ShortcutDefinition, Tag,
};
use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupSnapshot {
    pub version: u32,
    pub exported_at: String,
    pub books: Vec<Book>,
    pub chapters: Vec<crate::models::Chapter>,
    pub reading_positions: Vec<ReadingPosition>,
    pub settings: ReaderSettings,
    pub shortcuts: Vec<ShortcutDefinition>,
    #[serde(default)]
    pub favorites: Vec<String>,
    #[serde(default)]
    pub tags: Vec<Tag>,
    #[serde(default)]
    pub book_tags: Vec<BookTag>,
    #[serde(default)]
    pub notes: Vec<Note>,
}

pub fn export(connection: &Connection) -> rusqlite::Result<BackupSnapshot> {
    let books = db::list_books(connection)?;
    let mut chapters = Vec::new();
    for book in &books {
        let mut statement = connection.prepare(
            "SELECT id, book_id, chapter_index, title, content, start_offset, end_offset
             FROM chapters WHERE book_id = ?1 ORDER BY chapter_index",
        )?;
        chapters.extend(
            statement
                .query_map([&book.id], |row| {
                    Ok(crate::models::Chapter {
                        id: row.get(0)?,
                        book_id: row.get(1)?,
                        chapter_index: row.get(2)?,
                        title: row.get(3)?,
                        content: row.get(4)?,
                        start_offset: row.get(5)?,
                        end_offset: row.get(6)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?,
        );
    }
    let mut positions = Vec::new();
    let mut statement = connection.prepare(
        "SELECT book_id, chapter_id, paragraph_index, char_offset, percent, last_read_text, updated_at
         FROM reading_positions",
    )?;
    positions.extend(
        statement
            .query_map([], |row| {
                Ok(ReadingPosition {
                    book_id: row.get(0)?,
                    chapter_id: row.get(1)?,
                    paragraph_index: row.get(2)?,
                    char_offset: row.get(3)?,
                    percent: row.get(4)?,
                    last_read_text: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?,
    );
    let mut shortcuts = Vec::new();
    let mut statement = connection.prepare("SELECT action, shortcut, enabled FROM shortcuts")?;
    shortcuts.extend(
        statement
            .query_map([], |row| {
                Ok(ShortcutDefinition {
                    action: row.get(0)?,
                    shortcut: row.get(1)?,
                    enabled: row.get::<_, i64>(2)? != 0,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?,
    );
    let favorites = db::list_favorite_books(connection)?;
    let tags = db::list_tags(connection)?;
    let mut book_tags = Vec::new();
    let mut statement = connection.prepare("SELECT book_id, tag_id FROM book_tags")?;
    book_tags.extend(
        statement
            .query_map([], |row| {
                Ok(BookTag {
                    book_id: row.get(0)?,
                    tag_id: row.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?,
    );
    let mut notes = Vec::new();
    let mut statement = connection.prepare(
        "SELECT id, book_id, chapter_id, content, paragraph_index, char_offset, quote, created_at, updated_at FROM notes",
    )?;
    notes.extend(
        statement
            .query_map([], |row| {
                Ok(Note {
                    id: row.get(0)?,
                    book_id: row.get(1)?,
                    chapter_id: row.get(2)?,
                    content: row.get(3)?,
                    paragraph_index: row.get(4)?,
                    char_offset: row.get(5)?,
                    quote: row.get(6)?,
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?,
    );
    Ok(BackupSnapshot {
        version: 1,
        exported_at: Utc::now().to_rfc3339(),
        books,
        chapters,
        reading_positions: positions,
        settings: db::get_settings(connection)?,
        shortcuts,
        favorites,
        tags,
        book_tags,
        notes,
    })
}

pub fn restore(connection: &mut Connection, snapshot: BackupSnapshot) -> rusqlite::Result<()> {
    if snapshot.version != 1 {
        return Err(rusqlite::Error::InvalidParameterName(
            "unsupported backup version".into(),
        ));
    }
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "DELETE FROM reading_positions; DELETE FROM notes; DELETE FROM book_tags; DELETE FROM tags; DELETE FROM favorites; DELETE FROM chapter_search; DELETE FROM chapters; DELETE FROM books; DELETE FROM settings; DELETE FROM shortcuts;",
    )?;
    for book in &snapshot.books {
        transaction.execute(
            "INSERT INTO books (id,title,author,source_type,source_path,cover_path,total_chars,current_percent,created_at,updated_at,last_opened_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![book.id, book.title, book.author, book.source_type, book.source_path, book.cover_path, book.total_chars, book.current_percent, book.created_at, book.updated_at, book.last_opened_at],
        )?;
    }
    for chapter in &snapshot.chapters {
        transaction.execute(
            "INSERT INTO chapters (id,book_id,chapter_index,title,content,start_offset,end_offset) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![chapter.id, chapter.book_id, chapter.chapter_index, chapter.title, chapter.content, chapter.start_offset, chapter.end_offset],
        )?;
        db::index_chapter(&transaction, chapter)?;
    }
    for position in &snapshot.reading_positions {
        transaction.execute(
            "INSERT INTO reading_positions (book_id,chapter_id,paragraph_index,char_offset,percent,last_read_text,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![position.book_id, position.chapter_id, position.paragraph_index, position.char_offset, position.percent, position.last_read_text, position.updated_at],
        )?;
    }
    for favorite in &snapshot.favorites {
        transaction.execute(
            "INSERT INTO favorites (book_id, created_at) VALUES (?1, ?2)",
            params![favorite, Utc::now().to_rfc3339()],
        )?;
    }
    for tag in &snapshot.tags {
        transaction.execute(
            "INSERT INTO tags (id, name, created_at) VALUES (?1, ?2, ?3)",
            params![tag.id, tag.name, tag.created_at],
        )?;
    }
    for relation in &snapshot.book_tags {
        transaction.execute(
            "INSERT INTO book_tags (book_id, tag_id) VALUES (?1, ?2)",
            params![relation.book_id, relation.tag_id],
        )?;
    }
    for note in &snapshot.notes {
        transaction.execute(
            "INSERT INTO notes (id, book_id, chapter_id, content, paragraph_index, char_offset, quote, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![note.id, note.book_id, note.chapter_id, note.content, note.paragraph_index, note.char_offset, note.quote, note.created_at, note.updated_at],
        )?;
    }
    transaction.execute(
        "INSERT INTO settings (key,value) VALUES ('reader',?1)",
        [serde_json::to_string(&snapshot.settings).map_err(|_| rusqlite::Error::InvalidQuery)?],
    )?;
    let now = Utc::now().to_rfc3339();
    for shortcut in &snapshot.shortcuts {
        transaction.execute(
            "INSERT INTO shortcuts (action,shortcut,enabled,updated_at) VALUES (?1,?2,?3,?4)",
            params![shortcut.action, shortcut.shortcut, shortcut.enabled, now],
        )?;
    }
    transaction.commit()
}

#[cfg(test)]
mod tests {
    use super::{export, restore};
    use crate::db;
    use crate::models::{Note, ReaderSettings, ReadingPosition};
    use rusqlite::Connection;

    #[test]
    fn round_trips_books_chapters_progress_and_settings() {
        let source = Connection::open_in_memory().expect("source db");
        db::migrate(&source).expect("migrate source");
        source.execute(
            "INSERT INTO books (id,title,author,source_type,source_path,total_chars,current_percent,created_at,updated_at) VALUES ('book-1','测试书','作者','txt','/tmp/book.txt',12,42, 'now','now')",
            [],
        ).expect("insert book");
        source.execute(
            "INSERT INTO chapters (id,book_id,chapter_index,title,content,start_offset,end_offset) VALUES ('chapter-1','book-1',0,'第一章','正文',0,2)",
            [],
        ).expect("insert chapter");
        db::save_progress(
            &source,
            &ReadingPosition {
                book_id: "book-1".into(),
                chapter_id: "chapter-1".into(),
                paragraph_index: 1,
                char_offset: 2,
                percent: 42.0,
                last_read_text: Some("正文".into()),
                updated_at: "now".into(),
            },
        )
        .expect("save progress");
        db::save_settings(
            &source,
            &ReaderSettings {
                reader_mode: "excel".into(),
                ..ReaderSettings::default()
            },
        )
        .expect("save settings");

        let snapshot = export(&source).expect("export");
        let target = Connection::open_in_memory().expect("target db");
        db::migrate(&target).expect("migrate target");
        let mut target = target;
        restore(&mut target, snapshot).expect("restore");
        assert_eq!(db::list_books(&target).expect("list books").len(), 1);
        assert_eq!(
            db::chapter(&target, "book-1", "chapter-1")
                .expect("chapter")
                .unwrap()
                .content,
            "正文"
        );
        assert_eq!(
            db::get_progress(&target, "book-1")
                .expect("progress")
                .unwrap()
                .percent,
            42.0
        );
        assert_eq!(
            db::get_settings(&target).expect("settings").reader_mode,
            "excel"
        );
    }

    #[test]
    fn round_trips_annotations_and_accepts_legacy_snapshot_fields() {
        let source = Connection::open_in_memory().expect("source db");
        db::migrate(&source).expect("migrate source");
        source
            .execute(
                "INSERT INTO books (id,title,source_type,source_path,created_at,updated_at) VALUES ('book-1','测试书','txt','book.txt','now','now')",
                [],
            )
            .expect("book");
        assert!(db::toggle_favorite(&source, "book-1").expect("favorite"));
        db::set_book_tags(&source, "book-1", &["待读".into()]).expect("tags");
        db::save_note(
            &source,
            &Note {
                id: "note-1".into(),
                book_id: "book-1".into(),
                chapter_id: None,
                content: "备份笔记".into(),
                paragraph_index: None,
                char_offset: None,
                quote: None,
                created_at: "now".into(),
                updated_at: "now".into(),
            },
        )
        .expect("note");

        let snapshot = export(&source).expect("export");
        assert_eq!(snapshot.favorites, vec!["book-1"]);
        assert_eq!(snapshot.tags.len(), 1);
        assert_eq!(snapshot.book_tags.len(), 1);
        assert_eq!(snapshot.notes.len(), 1);

        let legacy = serde_json::json!({
            "version": 1,
            "exported_at": "now",
            "books": snapshot.books,
            "chapters": snapshot.chapters,
            "reading_positions": snapshot.reading_positions,
            "settings": snapshot.settings,
            "shortcuts": snapshot.shortcuts
        });
        let legacy_snapshot: super::BackupSnapshot =
            serde_json::from_value(legacy).expect("legacy backup");
        assert!(legacy_snapshot.favorites.is_empty());

        let mut target = Connection::open_in_memory().expect("target db");
        db::migrate(&target).expect("migrate target");
        restore(&mut target, snapshot).expect("restore");
        assert_eq!(
            db::list_favorite_books(&target).expect("favorites"),
            vec!["book-1"]
        );
        assert_eq!(
            db::get_book_tags(&target, "book-1").expect("tags")[0].name,
            "待读"
        );
        assert_eq!(
            db::list_notes(&target, "book-1").expect("notes")[0].content,
            "备份笔记"
        );
    }
}

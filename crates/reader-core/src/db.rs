use crate::models::{
    Book, Chapter, ChapterSummary, Note, ReaderSettings, ReadingPosition, SearchResult,
    ShortcutDefinition, Tag,
};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::Mutex;

pub struct DbState(pub Mutex<Connection>);

impl DbState {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let connection = Connection::open(path)?;
        migrate(&connection)?;
        Ok(Self(Mutex::new(connection)))
    }
}

pub fn migrate(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute_batch(
        "PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS books (
           id TEXT PRIMARY KEY, title TEXT NOT NULL, author TEXT, source_type TEXT NOT NULL,
           source_path TEXT NOT NULL, cover_path TEXT, total_chars INTEGER NOT NULL DEFAULT 0,
           current_percent REAL NOT NULL DEFAULT 0, created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
           last_opened_at TEXT
         );
         CREATE TABLE IF NOT EXISTS chapters (
           id TEXT PRIMARY KEY, book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
           chapter_index INTEGER NOT NULL, title TEXT NOT NULL, content TEXT NOT NULL,
           start_offset INTEGER NOT NULL, end_offset INTEGER NOT NULL, UNIQUE(book_id, chapter_index)
         );
         CREATE TABLE IF NOT EXISTS reading_positions (
           book_id TEXT PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE, chapter_id TEXT NOT NULL,
           paragraph_index INTEGER NOT NULL DEFAULT 0, char_offset INTEGER NOT NULL DEFAULT 0,
           percent REAL NOT NULL DEFAULT 0, last_read_text TEXT, updated_at TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS shortcuts (
           action TEXT PRIMARY KEY, shortcut TEXT NOT NULL, enabled INTEGER NOT NULL DEFAULT 1, updated_at TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_chapters_book ON chapters(book_id, chapter_index);
         CREATE TABLE IF NOT EXISTS favorites (
           book_id TEXT PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE,
           created_at TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS tags (
           id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE, created_at TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS book_tags (
           book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
           tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
           PRIMARY KEY(book_id, tag_id)
         );
         CREATE TABLE IF NOT EXISTS notes (
           id TEXT PRIMARY KEY, book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
           chapter_id TEXT REFERENCES chapters(id) ON DELETE SET NULL, content TEXT NOT NULL,
           paragraph_index INTEGER, char_offset INTEGER, quote TEXT,
           created_at TEXT NOT NULL, updated_at TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_notes_book ON notes(book_id, updated_at DESC);
         CREATE VIRTUAL TABLE IF NOT EXISTS chapter_search USING fts5(
           book_id UNINDEXED, chapter_id UNINDEXED, title, content
         );",
    )?;
    ensure_note_columns(connection)?;
    let indexed_count: i64 =
        connection.query_row("SELECT COUNT(*) FROM chapter_search", [], |row| row.get(0))?;
    let chapter_count: i64 =
        connection.query_row("SELECT COUNT(*) FROM chapters", [], |row| row.get(0))?;
    if indexed_count != chapter_count {
        connection.execute("DELETE FROM chapter_search", [])?;
        connection.execute(
            "INSERT INTO chapter_search (book_id, chapter_id, title, content)
             SELECT book_id, id, title, content FROM chapters",
            [],
        )?;
    }
    Ok(())
}

fn ensure_note_columns(connection: &Connection) -> rusqlite::Result<()> {
    let mut statement = connection.prepare("PRAGMA table_info(notes)")?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (name, definition) in [
        ("paragraph_index", "INTEGER"),
        ("char_offset", "INTEGER"),
        ("quote", "TEXT"),
    ] {
        if !columns.iter().any(|column| column == name) {
            connection.execute(
                &format!("ALTER TABLE notes ADD COLUMN {name} {definition}"),
                [],
            )?;
        }
    }
    Ok(())
}

pub fn list_books(connection: &Connection) -> rusqlite::Result<Vec<Book>> {
    let mut statement = connection.prepare(
        "SELECT id, title, author, source_type, source_path, cover_path, total_chars,
                current_percent, created_at, updated_at, last_opened_at
         FROM books ORDER BY COALESCE(last_opened_at, updated_at) DESC",
    )?;
    let rows = statement
        .query_map([], |row| {
            Ok(Book {
                id: row.get(0)?,
                title: row.get(1)?,
                author: row.get(2)?,
                source_type: row.get(3)?,
                source_path: row.get(4)?,
                cover_path: row.get(5)?,
                total_chars: row.get(6)?,
                current_percent: row.get(7)?,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
                last_opened_at: row.get(10)?,
            })
        })?
        .collect();
    rows
}

pub fn get_book(connection: &Connection, book_id: &str) -> rusqlite::Result<Option<Book>> {
    list_books(connection).map(|books| books.into_iter().find(|book| book.id == book_id))
}

pub fn find_duplicate_book(
    connection: &Connection,
    source_path: &str,
    title: &str,
) -> rusqlite::Result<Option<Book>> {
    connection
        .query_row(
            "SELECT id, title, author, source_type, source_path, cover_path, total_chars,
                    current_percent, created_at, updated_at, last_opened_at
             FROM books
             WHERE source_path = ?1 OR (source_type = 'txt' AND title = ?2)
             ORDER BY source_path = ?1 DESC, updated_at DESC LIMIT 1",
            params![source_path, title],
            |row| {
                Ok(Book {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    author: row.get(2)?,
                    source_type: row.get(3)?,
                    source_path: row.get(4)?,
                    cover_path: row.get(5)?,
                    total_chars: row.get(6)?,
                    current_percent: row.get(7)?,
                    created_at: row.get(8)?,
                    updated_at: row.get(9)?,
                    last_opened_at: row.get(10)?,
                })
            },
        )
        .optional()
}

pub fn rename_book(connection: &Connection, book_id: &str, title: &str) -> rusqlite::Result<()> {
    connection.execute(
        "UPDATE books SET title = ?2, updated_at = ?3 WHERE id = ?1",
        params![book_id, title.trim(), Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

pub fn delete_book(connection: &Connection, book_id: &str) -> rusqlite::Result<()> {
    let transaction = connection.unchecked_transaction()?;
    transaction.execute("DELETE FROM chapter_search WHERE book_id = ?1", [book_id])?;
    transaction.execute("DELETE FROM books WHERE id = ?1", [book_id])?;
    transaction.commit()
}

pub fn chapter_summaries(
    connection: &Connection,
    book_id: &str,
) -> rusqlite::Result<Vec<ChapterSummary>> {
    let mut statement = connection.prepare(
        "SELECT id, book_id, chapter_index, title, start_offset, end_offset
         FROM chapters WHERE book_id = ?1 ORDER BY chapter_index",
    )?;
    let rows = statement
        .query_map([book_id], |row| {
            Ok(ChapterSummary {
                id: row.get(0)?,
                book_id: row.get(1)?,
                chapter_index: row.get(2)?,
                title: row.get(3)?,
                start_offset: row.get(4)?,
                end_offset: row.get(5)?,
            })
        })?
        .collect();
    rows
}

pub fn chapter(
    connection: &Connection,
    book_id: &str,
    chapter_id: &str,
) -> rusqlite::Result<Option<Chapter>> {
    connection
        .query_row(
            "SELECT id, book_id, chapter_index, title, content, start_offset, end_offset
             FROM chapters WHERE book_id = ?1 AND id = ?2",
            params![book_id, chapter_id],
            |row| {
                Ok(Chapter {
                    id: row.get(0)?,
                    book_id: row.get(1)?,
                    chapter_index: row.get(2)?,
                    title: row.get(3)?,
                    content: row.get(4)?,
                    start_offset: row.get(5)?,
                    end_offset: row.get(6)?,
                })
            },
        )
        .optional()
}

pub fn search_books(
    connection: &Connection,
    query: &str,
    limit: usize,
) -> rusqlite::Result<Vec<SearchResult>> {
    search_books_filtered(connection, query, limit, None)
}

pub fn search_books_filtered(
    connection: &Connection,
    query: &str,
    limit: usize,
    book_id: Option<&str>,
) -> rusqlite::Result<Vec<SearchResult>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let match_query = format!("\"{}\"", query.replace('"', "\"\""));
    let fts_results = (|| -> rusqlite::Result<Vec<SearchResult>> {
        let mut statement = connection.prepare(
            "SELECT s.book_id, b.title, s.chapter_id, c.chapter_index, s.title,
                    COALESCE(NULLIF(snippet(chapter_search, 3, '[', ']', '…', 18), ''), substr(s.content, 1, 180))
             FROM chapter_search s
             JOIN books b ON b.id = s.book_id
             JOIN chapters c ON c.id = s.chapter_id
             WHERE chapter_search MATCH ?1 AND (?3 IS NULL OR s.book_id = ?3)
             ORDER BY COALESCE(b.last_opened_at, b.updated_at) DESC, c.chapter_index
             LIMIT ?2",
        )?;
        let results = statement
            .query_map(params![match_query, limit as i64, book_id], |row| {
                Ok(SearchResult {
                    book_id: row.get(0)?,
                    book_title: row.get(1)?,
                    chapter_id: row.get(2)?,
                    chapter_index: row.get(3)?,
                    chapter_title: row.get(4)?,
                    excerpt: row.get(5)?,
                })
            })?
            .collect();
        results
    })();
    if let Ok(results) = fts_results {
        if !results.is_empty() {
            return Ok(results);
        }
    }
    let mut statement = connection.prepare(
        "SELECT s.book_id, b.title, s.chapter_id, c.chapter_index, s.title,
                substr(s.content, 1, 180)
         FROM chapter_search s
         JOIN books b ON b.id = s.book_id
         JOIN chapters c ON c.id = s.chapter_id
         WHERE (s.title LIKE ?1 OR s.content LIKE ?1)
           AND (?3 IS NULL OR s.book_id = ?3)
         ORDER BY COALESCE(b.last_opened_at, b.updated_at) DESC, c.chapter_index
         LIMIT ?2",
    )?;
    let results = statement
        .query_map(
            params![format!("%{}%", query), limit as i64, book_id],
            |row| {
                Ok(SearchResult {
                    book_id: row.get(0)?,
                    book_title: row.get(1)?,
                    chapter_id: row.get(2)?,
                    chapter_index: row.get(3)?,
                    chapter_title: row.get(4)?,
                    excerpt: row.get(5)?,
                })
            },
        )?
        .collect();
    results
}

pub fn index_chapter(connection: &Connection, chapter: &Chapter) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT INTO chapter_search (book_id, chapter_id, title, content) VALUES (?1, ?2, ?3, ?4)",
        params![chapter.book_id, chapter.id, chapter.title, chapter.content],
    )?;
    Ok(())
}

pub fn update_chapter_content(connection: &Connection, chapter: &Chapter) -> rusqlite::Result<()> {
    let transaction = connection.unchecked_transaction()?;
    let updated = transaction.execute(
        "UPDATE chapters SET content = ?2, start_offset = ?3, end_offset = ?4 WHERE id = ?1 AND book_id = ?5",
        params![
            chapter.id,
            chapter.content,
            chapter.start_offset,
            chapter.end_offset,
            chapter.book_id,
        ],
    )?;
    if updated != 1 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    transaction.execute(
        "DELETE FROM chapter_search WHERE chapter_id = ?1",
        [&chapter.id],
    )?;
    index_chapter(&transaction, chapter)?;
    transaction.commit()
}

pub fn insert_book_with_chapters(
    connection: &mut Connection,
    book: &Book,
    chapters: &[Chapter],
) -> rusqlite::Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute(
        "INSERT INTO books (id, title, author, source_type, source_path, cover_path, total_chars, current_percent, created_at, updated_at, last_opened_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            book.id,
            book.title,
            book.author,
            book.source_type,
            book.source_path,
            book.cover_path,
            book.total_chars,
            book.current_percent,
            book.created_at,
            book.updated_at,
            book.last_opened_at,
        ],
    )?;
    for chapter in chapters {
        transaction.execute(
            "INSERT INTO chapters (id, book_id, chapter_index, title, content, start_offset, end_offset)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                chapter.id,
                chapter.book_id,
                chapter.chapter_index,
                chapter.title,
                chapter.content,
                chapter.start_offset,
                chapter.end_offset,
            ],
        )?;
        index_chapter(&transaction, chapter)?;
    }
    transaction.commit()
}

pub fn remove_book_search_index(connection: &Connection, book_id: &str) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM chapter_search WHERE book_id = ?1", [book_id])?;
    Ok(())
}

pub fn list_favorite_books(connection: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut statement =
        connection.prepare("SELECT book_id FROM favorites ORDER BY created_at DESC")?;
    let rows = statement.query_map([], |row| row.get(0))?.collect();
    rows
}

pub fn toggle_favorite(connection: &Connection, book_id: &str) -> rusqlite::Result<bool> {
    let exists: Option<String> = connection
        .query_row(
            "SELECT book_id FROM favorites WHERE book_id = ?1",
            [book_id],
            |row| row.get(0),
        )
        .optional()?;
    if exists.is_some() {
        connection.execute("DELETE FROM favorites WHERE book_id = ?1", [book_id])?;
        Ok(false)
    } else {
        connection.execute(
            "INSERT INTO favorites (book_id, created_at) VALUES (?1, ?2)",
            params![book_id, Utc::now().to_rfc3339()],
        )?;
        Ok(true)
    }
}

pub fn list_tags(connection: &Connection) -> rusqlite::Result<Vec<Tag>> {
    let mut statement =
        connection.prepare("SELECT id, name, created_at FROM tags ORDER BY name COLLATE NOCASE")?;
    let rows = statement
        .query_map([], |row| {
            Ok(Tag {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
            })
        })?
        .collect();
    rows
}

pub fn get_book_tags(connection: &Connection, book_id: &str) -> rusqlite::Result<Vec<Tag>> {
    let mut statement = connection.prepare(
        "SELECT t.id, t.name, t.created_at FROM tags t JOIN book_tags bt ON bt.tag_id = t.id
         WHERE bt.book_id = ?1 ORDER BY t.name COLLATE NOCASE",
    )?;
    let rows = statement
        .query_map([book_id], |row| {
            Ok(Tag {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
            })
        })?
        .collect();
    rows
}

pub fn set_book_tags(
    connection: &Connection,
    book_id: &str,
    names: &[String],
) -> rusqlite::Result<Vec<Tag>> {
    let transaction = connection.unchecked_transaction()?;
    transaction.execute("DELETE FROM book_tags WHERE book_id = ?1", [book_id])?;
    for raw_name in names {
        let name = raw_name.trim();
        if name.is_empty() {
            continue;
        }
        let id = format!("tag-{:x}", md5::compute(name.to_lowercase().as_bytes()));
        transaction.execute(
            "INSERT INTO tags (id, name, created_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(name) DO UPDATE SET name = excluded.name",
            params![id, name, Utc::now().to_rfc3339()],
        )?;
        let tag_id: String =
            transaction.query_row("SELECT id FROM tags WHERE name = ?1", [name], |row| {
                row.get(0)
            })?;
        transaction.execute(
            "INSERT OR IGNORE INTO book_tags (book_id, tag_id) VALUES (?1, ?2)",
            params![book_id, tag_id],
        )?;
    }
    transaction.commit()?;
    get_book_tags(connection, book_id)
}

pub fn list_notes(connection: &Connection, book_id: &str) -> rusqlite::Result<Vec<Note>> {
    let mut statement = connection.prepare(
        "SELECT id, book_id, chapter_id, content, paragraph_index, char_offset, quote, created_at, updated_at FROM notes
         WHERE book_id = ?1 ORDER BY updated_at DESC",
    )?;
    let rows = statement
        .query_map([book_id], |row| {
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
        .collect();
    rows
}

pub fn save_note(connection: &Connection, note: &Note) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT INTO notes (id, book_id, chapter_id, content, paragraph_index, char_offset, quote, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(id) DO UPDATE SET chapter_id=excluded.chapter_id, content=excluded.content,
           paragraph_index=excluded.paragraph_index, char_offset=excluded.char_offset, quote=excluded.quote, updated_at=excluded.updated_at",
        params![note.id, note.book_id, note.chapter_id, note.content, note.paragraph_index, note.char_offset, note.quote, note.created_at, note.updated_at],
    )?;
    Ok(())
}

pub fn delete_note(connection: &Connection, note_id: &str) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM notes WHERE id = ?1", [note_id])?;
    Ok(())
}

pub fn save_progress(connection: &Connection, position: &ReadingPosition) -> rusqlite::Result<()> {
    let now = Utc::now().to_rfc3339();
    connection.execute(
        "INSERT INTO reading_positions (book_id, chapter_id, paragraph_index, char_offset, percent, last_read_text, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(book_id) DO UPDATE SET chapter_id=excluded.chapter_id, paragraph_index=excluded.paragraph_index,
           char_offset=excluded.char_offset, percent=excluded.percent, last_read_text=excluded.last_read_text, updated_at=excluded.updated_at",
        params![position.book_id, position.chapter_id, position.paragraph_index, position.char_offset, position.percent, position.last_read_text, now],
    )?;
    connection.execute(
        "UPDATE books SET current_percent = ?2, updated_at = ?3, last_opened_at = ?3 WHERE id = ?1",
        params![position.book_id, position.percent, now],
    )?;
    Ok(())
}

pub fn get_progress(
    connection: &Connection,
    book_id: &str,
) -> rusqlite::Result<Option<ReadingPosition>> {
    connection
        .query_row(
            "SELECT book_id, chapter_id, paragraph_index, char_offset, percent, last_read_text, updated_at
             FROM reading_positions WHERE book_id = ?1",
            [book_id],
            |row| {
                Ok(ReadingPosition {
                    book_id: row.get(0)?, chapter_id: row.get(1)?, paragraph_index: row.get(2)?,
                    char_offset: row.get(3)?, percent: row.get(4)?, last_read_text: row.get(5)?, updated_at: row.get(6)?,
                })
            },
        )
        .optional()
}

pub fn get_settings(connection: &Connection) -> rusqlite::Result<ReaderSettings> {
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM settings WHERE key = 'reader'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    Ok(value
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default())
}

pub fn save_settings(connection: &Connection, settings: &ReaderSettings) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT INTO settings (key, value) VALUES ('reader', ?1)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [serde_json::to_string(settings).unwrap_or_else(|_| "{}".into())],
    )?;
    Ok(())
}

pub fn list_shortcuts(connection: &Connection) -> rusqlite::Result<Vec<ShortcutDefinition>> {
    let mut statement =
        connection.prepare("SELECT action, shortcut, enabled FROM shortcuts ORDER BY action")?;
    let rows = statement
        .query_map([], |row| {
            Ok(ShortcutDefinition {
                action: row.get(0)?,
                shortcut: row.get(1)?,
                enabled: row.get::<_, i64>(2)? != 0,
            })
        })?
        .collect();
    rows
}

pub fn save_shortcut(
    connection: &Connection,
    shortcut: &ShortcutDefinition,
) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT INTO shortcuts (action, shortcut, enabled, updated_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(action) DO UPDATE SET shortcut=excluded.shortcut, enabled=excluded.enabled, updated_at=excluded.updated_at",
        params![shortcut.action, shortcut.shortcut, shortcut.enabled, Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

pub fn clear_shortcuts(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM shortcuts", [])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        get_book, get_book_tags, insert_book_with_chapters, list_favorite_books, list_notes,
        migrate, save_note, search_books, search_books_filtered, set_book_tags, toggle_favorite,
        update_chapter_content,
    };
    use crate::models::{Book, Chapter, Note};
    use chrono::Utc;
    use rusqlite::Connection;

    fn deletion_fixture() -> Connection {
        let connection = Connection::open_in_memory().expect("db");
        migrate(&connection).expect("migrate");
        connection.execute_batch(
            "INSERT INTO books (id,title,source_type,source_path,created_at,updated_at) VALUES ('book','测试书','txt','book.txt','now','now');
             INSERT INTO chapters (id,book_id,chapter_index,title,content,start_offset,end_offset) VALUES ('chapter','book',0,'第一章','删除回归关键词',0,7);
             INSERT INTO reading_positions (book_id,chapter_id,updated_at) VALUES ('book','chapter','now');
             INSERT INTO favorites (book_id,created_at) VALUES ('book','now');
             INSERT INTO notes (id,book_id,chapter_id,content,created_at,updated_at) VALUES ('note','book','chapter','笔记','now','now');
             INSERT INTO tags (id,name,created_at) VALUES ('tag','待读','now');
             INSERT INTO book_tags (book_id,tag_id) VALUES ('book','tag');"
        ).expect("seed library");
        migrate(&connection).expect("index chapters");
        connection
    }

    #[test]
    fn deletes_book_with_progress_annotations_and_search_index() {
        let connection = deletion_fixture();
        super::delete_book(&connection, "book").expect("delete");
        for table in [
            "books",
            "chapters",
            "reading_positions",
            "favorites",
            "notes",
            "book_tags",
            "chapter_search",
        ] {
            let count: i64 = connection
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get(0)
                })
                .expect("count");
            assert_eq!(count, 0, "orphaned rows in {table}");
        }
    }

    #[test]
    fn failed_book_delete_preserves_search_index_and_content() {
        let connection = deletion_fixture();
        connection.execute_batch("CREATE TRIGGER reject_delete BEFORE DELETE ON books BEGIN SELECT RAISE(ABORT, 'simulated failure'); END;").expect("trigger");
        assert!(super::delete_book(&connection, "book").is_err());
        assert!(get_book(&connection, "book").expect("book").is_some());
        assert_eq!(
            search_books(&connection, "删除回归关键词", 10)
                .expect("search")
                .len(),
            1
        );
        assert_eq!(list_notes(&connection, "book").expect("notes").len(), 1);
    }

    #[test]
    fn indexes_chapter_text_for_full_text_search() {
        let connection = Connection::open_in_memory().expect("db");
        migrate(&connection).expect("migrate");
        connection
            .execute(
                "INSERT INTO books (id,title,source_type,source_path,created_at,updated_at) VALUES ('book','测试书','txt','book.txt','now','now')",
                [],
            )
            .expect("book");
        connection
            .execute(
                "INSERT INTO chapters (id,book_id,chapter_index,title,content,start_offset,end_offset) VALUES ('chapter','book',0,'第一章','星河在夜空中闪烁。',0,10)",
                [],
            )
            .expect("chapter");
        migrate(&connection).expect("rebuild index");
        let results = search_books(&connection, "星河", 10).expect("search");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].book_id, "book");
        assert!(results[0].excerpt.contains("星河"));
    }

    #[test]
    fn filters_full_text_results_by_book() {
        let connection = Connection::open_in_memory().expect("db");
        migrate(&connection).expect("migrate");
        for (book_id, title, chapter_id) in [
            ("book-a", "甲书", "chapter-a"),
            ("book-b", "乙书", "chapter-b"),
        ] {
            connection
                .execute(
                    "INSERT INTO books (id,title,source_type,source_path,created_at,updated_at) VALUES (?1,?2,'txt',?3,'now','now')",
                    rusqlite::params![book_id, title, format!("{book_id}.txt")],
                )
                .expect("book");
            connection
                .execute(
                    "INSERT INTO chapters (id,book_id,chapter_index,title,content,start_offset,end_offset) VALUES (?1,?2,0,'第一章','共同关键词',0,10)",
                    rusqlite::params![chapter_id, book_id],
                )
                .expect("chapter");
        }
        migrate(&connection).expect("rebuild index");
        let results =
            search_books_filtered(&connection, "共同关键词", 10, Some("book-b")).expect("search");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].book_id, "book-b");
    }

    #[test]
    fn manages_favorites_tags_and_notes() {
        let connection = Connection::open_in_memory().expect("db");
        migrate(&connection).expect("migrate");
        connection
            .execute(
                "INSERT INTO books (id,title,source_type,source_path,created_at,updated_at) VALUES ('book','测试书','txt','book.txt','now','now')",
                [],
            )
            .expect("book");
        connection
            .execute(
                "INSERT INTO chapters (id,book_id,chapter_index,title,content,start_offset,end_offset) VALUES ('chapter-1','book',0,'第一章','正文',0,2)",
                [],
            )
            .expect("chapter");

        assert!(toggle_favorite(&connection, "book").expect("favorite on"));
        assert_eq!(
            list_favorite_books(&connection).expect("favorites"),
            vec!["book"]
        );
        assert!(!toggle_favorite(&connection, "book").expect("favorite off"));
        assert!(list_favorite_books(&connection)
            .expect("favorites")
            .is_empty());

        let tags =
            set_book_tags(&connection, "book", &["悬疑".into(), "待读".into()]).expect("set tags");
        assert_eq!(
            tags.iter().map(|tag| tag.name.as_str()).collect::<Vec<_>>(),
            vec!["待读", "悬疑"]
        );
        let replaced = set_book_tags(&connection, "book", &["已读".into()]).expect("replace tags");
        assert_eq!(replaced[0].name, "已读");
        assert_eq!(
            get_book_tags(&connection, "book").expect("book tags").len(),
            1
        );

        let note = Note {
            id: "note-1".into(),
            book_id: "book".into(),
            chapter_id: Some("chapter-1".into()),
            content: "先记下这个线索".into(),
            paragraph_index: None,
            char_offset: None,
            quote: None,
            created_at: "now".into(),
            updated_at: "now".into(),
        };
        save_note(&connection, &note).expect("save note");
        let mut updated = note.clone();
        updated.content = "线索已确认".into();
        updated.updated_at = "later".into();
        save_note(&connection, &updated).expect("update note");
        let notes = list_notes(&connection, "book").expect("notes");
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].content, "线索已确认");
        super::delete_note(&connection, "note-1").expect("delete note");
        assert!(list_notes(&connection, "book").expect("notes").is_empty());
    }

    #[test]
    fn inserts_book_chapters_and_search_index_in_one_transaction() {
        let mut connection = Connection::open_in_memory().expect("db");
        migrate(&connection).expect("migrate");
        let now = Utc::now().to_rfc3339();
        let book = Book {
            id: "imported-book".into(),
            title: "导入测试".into(),
            author: None,
            source_type: "txt".into(),
            source_path: "fixture.txt".into(),
            cover_path: None,
            total_chars: 8,
            current_percent: 0.0,
            created_at: now.clone(),
            updated_at: now,
            last_opened_at: None,
        };
        let chapters = vec![Chapter {
            id: "imported-book-0".into(),
            book_id: book.id.clone(),
            chapter_index: 0,
            title: "第一章".into(),
            content: "星河正文".into(),
            start_offset: 0,
            end_offset: 8,
        }];
        insert_book_with_chapters(&mut connection, &book, &chapters).expect("insert");
        assert_eq!(
            list_favorite_books(&connection).expect("favorites").len(),
            0
        );
        let results = search_books(&connection, "星河", 10).expect("search");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].book_id, book.id);
    }

    #[test]
    fn failed_import_rolls_back_without_touching_existing_books() {
        let mut connection = Connection::open_in_memory().expect("db");
        migrate(&connection).expect("migrate");
        connection
            .execute(
                "INSERT INTO books (id,title,source_type,source_path,created_at,updated_at)
                 VALUES ('existing','已有书','txt','existing.txt','now','now')",
                [],
            )
            .expect("existing book");
        let now = Utc::now().to_rfc3339();
        let book = Book {
            id: "broken-import".into(),
            title: "失败导入".into(),
            author: None,
            source_type: "txt".into(),
            source_path: "broken.txt".into(),
            cover_path: None,
            total_chars: 10,
            current_percent: 0.0,
            created_at: now.clone(),
            updated_at: now,
            last_opened_at: None,
        };
        let chapters = vec![
            Chapter {
                id: "duplicate-chapter".into(),
                book_id: book.id.clone(),
                chapter_index: 0,
                title: "第一章".into(),
                content: "第一段".into(),
                start_offset: 0,
                end_offset: 3,
            },
            Chapter {
                id: "duplicate-chapter".into(),
                book_id: book.id.clone(),
                chapter_index: 1,
                title: "第二章".into(),
                content: "第二段".into(),
                start_offset: 3,
                end_offset: 6,
            },
        ];
        assert!(insert_book_with_chapters(&mut connection, &book, &chapters).is_err());
        assert!(get_book(&connection, &book.id)
            .expect("broken import lookup")
            .is_none());
        assert_eq!(
            get_book(&connection, "existing")
                .expect("existing lookup")
                .expect("existing book")
                .title,
            "已有书"
        );
    }

    #[test]
    fn updates_chapter_content_and_search_index_atomically() {
        let mut connection = Connection::open_in_memory().expect("db");
        migrate(&connection).expect("migrate");
        let now = Utc::now().to_rfc3339();
        let book = Book {
            id: "source-book".into(),
            title: "在线书".into(),
            author: Some("作者".into()),
            source_type: "source".into(),
            source_path: "qimao:book".into(),
            cover_path: None,
            total_chars: 0,
            current_percent: 0.0,
            created_at: now.clone(),
            updated_at: now,
            last_opened_at: None,
        };
        let chapter = Chapter {
            id: "source-book:chapter".into(),
            book_id: book.id.clone(),
            chapter_index: 0,
            title: "第一章".into(),
            content: String::new(),
            start_offset: 0,
            end_offset: 0,
        };
        insert_book_with_chapters(&mut connection, &book, &[chapter.clone()]).expect("insert");
        let updated = Chapter {
            content: "在线正文".into(),
            end_offset: 4,
            ..chapter
        };
        update_chapter_content(&connection, &updated).expect("update");
        assert_eq!(
            super::chapter(&connection, "source-book", "source-book:chapter")
                .expect("chapter")
                .expect("row")
                .content,
            "在线正文"
        );
        assert_eq!(
            search_books(&connection, "在线正文", 10)
                .expect("search")
                .len(),
            1
        );
    }

    #[test]
    fn opens_legacy_database_settings_without_rebuilding_data() {
        let path = std::env::temp_dir().join(format!(
            "reader-core-legacy-{}-{}.sqlite",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        {
            let connection = Connection::open(&path).expect("legacy db");
            connection
                .execute_batch(
                    "CREATE TABLE books (id TEXT PRIMARY KEY, title TEXT NOT NULL, author TEXT, source_type TEXT NOT NULL, source_path TEXT NOT NULL, cover_path TEXT, total_chars INTEGER NOT NULL DEFAULT 0, current_percent REAL NOT NULL DEFAULT 0, created_at TEXT NOT NULL, updated_at TEXT NOT NULL, last_opened_at TEXT);
                     CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                     INSERT INTO books (id,title,source_type,source_path,created_at,updated_at) VALUES ('legacy','旧书','txt','legacy.txt','now','now');
                     INSERT INTO settings (key,value) VALUES ('reader','{\"reader_mode\":\"word\",\"color_theme\":\"light\",\"font_scale\":\"medium\"}');",
                )
                .expect("legacy schema");
        }
        let state = super::DbState::open(&path).expect("open legacy database");
        let connection = state.0.lock().expect("lock");
        assert_eq!(
            get_book(&connection, "legacy")
                .expect("book")
                .unwrap()
                .title,
            "旧书"
        );
        assert_eq!(
            super::get_settings(&connection)
                .expect("settings")
                .reading_width,
            760
        );
        drop(connection);
        std::fs::remove_file(path).expect("cleanup");
    }
}

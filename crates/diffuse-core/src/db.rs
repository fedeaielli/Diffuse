use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::Result;
use crate::model::{
    locator_text, Chat, Chunk, FileEntry, FileKind, FileStatus, Hit, NewMessage, Project,
    StoredMessage,
};

pub struct Db {
    conn: Connection,
    /// Vectors decoded once per project and generation. The key check makes a
    /// stale entry impossible: every write bumps the generation counter.
    vector_cache: RefCell<HashMap<i64, VectorCacheEntry>>,
}

struct VectorCacheEntry {
    generation: i64,
    model: String,
    dim: usize,
    rows: Arc<Vec<VectorRow>>,
}

pub struct VectorRow {
    pub hit: Hit,
    pub values: Vec<f32>,
    pub norm: f32,
}

pub struct FileMeta {
    pub hash: String,
    pub size: u64,
    pub mtime: i64,
    pub status: String,
}

pub struct Ingest<'a> {
    pub rel_path: &'a str,
    pub hash: &'a str,
    pub size: u64,
    pub mtime: i64,
    pub kind: FileKind,
    pub status: FileStatus,
    pub error: Option<&'a str>,
    pub chunks: &'a [Chunk],
    pub vectors: Vec<Vec<f32>>,
    pub model: &'a str,
    pub dim: usize,
}

fn chat_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Chat> {
    Ok(Chat {
        id: row.get(0)?,
        project_id: row.get(1)?,
        title: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
        settings_json: row.get(5)?,
    })
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn message_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredMessage> {
    Ok(StoredMessage {
        id: row.get(0)?,
        chat_id: row.get(1)?,
        role: row.get(2)?,
        content: row.get(3)?,
        reasoning: row.get(4)?,
        created_at: row.get(5)?,
        model: row.get(6)?,
        tokens_in: row.get(7)?,
        tokens_out: row.get(8)?,
        citations_json: row.get(9)?,
        error: row.get(10)?,
        duration_ms: row.get(11)?,
        attachments_json: row.get(12)?,
    })
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Self::connect(path)?;
        // No indexing job survives a restart: a stale "indexing" row would
        // leave the project spinner stuck forever.
        db.conn.execute(
            "UPDATE projects SET status = 'idle' WHERE status = 'indexing'",
            [],
        )?;
        Ok(db)
    }

    /// Second connection for an index run, so the UI can keep reading.
    /// shortcut: WAL serializes writes; upgrade if a write ever exceeds busy_timeout.
    pub fn connect(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        let mut db = Self {
            conn,
            vector_cache: RefCell::new(HashMap::new()),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&mut self) -> Result<()> {
        let version: i64 = self.conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version == 0 {
        self.conn.execute_batch(
            "BEGIN;
             CREATE TABLE projects (
                 id INTEGER PRIMARY KEY,
                 path TEXT UNIQUE NOT NULL,
                 name TEXT NOT NULL,
                 added_at INTEGER NOT NULL,
                 last_opened_at INTEGER,
                 excludes_json TEXT NOT NULL DEFAULT '[]',
                 status TEXT NOT NULL
             );
             CREATE TABLE files (
                 id INTEGER PRIMARY KEY,
                 project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                 rel_path TEXT NOT NULL,
                 hash TEXT NOT NULL,
                 size INTEGER NOT NULL,
                 mtime INTEGER NOT NULL,
                 kind TEXT NOT NULL,
                 parser TEXT NOT NULL,
                 status TEXT NOT NULL,
                 error TEXT,
                 indexed_at INTEGER,
                 UNIQUE(project_id, rel_path)
             );
             CREATE INDEX files_project ON files(project_id);
             CREATE TABLE chunks (
                 id INTEGER PRIMARY KEY,
                 file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
                 ordinal INTEGER NOT NULL,
                 text TEXT NOT NULL,
                 tokens INTEGER NOT NULL,
                 start_line INTEGER,
                 end_line INTEGER,
                 page_start INTEGER,
                 page_end INTEGER,
                 locator_kind TEXT NOT NULL,
                 locator_start INTEGER NOT NULL,
                 locator_end INTEGER NOT NULL
             );
             CREATE INDEX chunks_file ON chunks(file_id);
             CREATE VIRTUAL TABLE chunks_fts USING fts5(
                 text,
                 content='chunks',
                 content_rowid='id',
                 tokenize='unicode61 remove_diacritics 2 tokenchars ''_'''
             );
             CREATE TRIGGER chunks_ai AFTER INSERT ON chunks BEGIN
                 INSERT INTO chunks_fts(rowid, text) VALUES (new.id, new.text);
             END;
             CREATE TRIGGER chunks_ad AFTER DELETE ON chunks BEGIN
                 INSERT INTO chunks_fts(chunks_fts, rowid, text) VALUES ('delete', old.id, old.text);
             END;
             CREATE TRIGGER chunks_au AFTER UPDATE ON chunks BEGIN
                 INSERT INTO chunks_fts(chunks_fts, rowid, text) VALUES ('delete', old.id, old.text);
                 INSERT INTO chunks_fts(rowid, text) VALUES (new.id, new.text);
             END;
             CREATE TABLE embeddings (
                 chunk_id INTEGER PRIMARY KEY REFERENCES chunks(id) ON DELETE CASCADE,
                 model TEXT NOT NULL,
                 dim INTEGER NOT NULL,
                 norm REAL NOT NULL,
                 vec BLOB NOT NULL
             );
             CREATE INDEX embeddings_model ON embeddings(model);
             CREATE TABLE chats (
                 id INTEGER PRIMARY KEY,
                 project_id INTEGER REFERENCES projects(id) ON DELETE CASCADE,
                 title TEXT NOT NULL,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL,
                 settings_json TEXT
             );
             CREATE INDEX chats_project ON chats(project_id);
             CREATE TABLE messages (
                 id INTEGER PRIMARY KEY,
                 chat_id INTEGER NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
                 role TEXT NOT NULL,
                 content TEXT NOT NULL,
                 reasoning TEXT,
                 created_at INTEGER NOT NULL,
                 model TEXT,
                 tokens_in INTEGER,
                 tokens_out INTEGER,
                 citations_json TEXT,
                 error TEXT
             );
             CREATE INDEX messages_chat ON messages(chat_id);
             CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             PRAGMA user_version = 1;
             COMMIT;",
        )?;
        }
        if version < 2 {
            self.conn.execute_batch(
                "BEGIN;
                 ALTER TABLE messages ADD COLUMN duration_ms INTEGER;
                 PRAGMA user_version = 2;
                 COMMIT;",
            )?;
        }
        if version < 3 {
            self.conn.execute_batch(
                "BEGIN;
                 ALTER TABLE messages ADD COLUMN attachments_json TEXT;
                 PRAGMA user_version = 3;
                 COMMIT;",
            )?;
        }
        if version < 4 {
            self.conn.execute_batch(
                "BEGIN;
                 CREATE TABLE links (
                     source_file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
                     target_file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
                     PRIMARY KEY (source_file_id, target_file_id)
                 );
                 CREATE INDEX links_target ON links(target_file_id);
                 PRAGMA user_version = 4;
                 COMMIT;",
            )?;
        }
        Ok(())
    }

    pub fn add_project(&mut self, path: &Path, name: &str) -> Result<Project> {
        let path = path.to_string_lossy().to_string();
        let added = now();
        self.conn.execute(
            "INSERT INTO projects(path, name, added_at, status) VALUES (?1, ?2, ?3, 'idle')
             ON CONFLICT(path) DO UPDATE SET name = excluded.name",
            params![path, name, added],
        )?;
        let project = self.project_by_path(&path)?.expect("inserted project");
        self.conn.execute(
            "INSERT INTO meta(key, value) VALUES (?1, '0') ON CONFLICT(key) DO NOTHING",
            params![format!("generation:{}", project.id)],
        )?;
        Ok(project)
    }

    pub fn project_by_path(&self, path: &str) -> Result<Option<Project>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, path, name, added_at, last_opened_at, status FROM projects WHERE path = ?1",
                params![path],
                row_to_project,
            )
            .optional()?)
    }

    pub fn project(&self, id: i64) -> Result<Option<Project>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, path, name, added_at, last_opened_at, status FROM projects WHERE id = ?1",
                params![id],
                row_to_project,
            )
            .optional()?)
    }

    pub fn projects(&self) -> Result<Vec<Project>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, name, added_at, last_opened_at, status FROM projects ORDER BY name",
        )?;
        let rows = stmt.query_map([], row_to_project)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn files(&self, project_id: i64) -> Result<Vec<FileEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT rel_path, kind, status, error, size FROM files
             WHERE project_id = ?1 ORDER BY rel_path",
        )?;
        let rows = stmt.query_map(params![project_id], |row| {
            Ok(FileEntry {
                rel_path: row.get(0)?,
                kind: row.get(1)?,
                status: row.get(2)?,
                error: row.get(3)?,
                size: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Removes every project, chat and cached vector. Settings and the model
    /// weights live outside the DB and survive.
    pub fn reset_data(&mut self) -> Result<()> {
        self.conn.execute_batch(
            "BEGIN; DELETE FROM projects; DELETE FROM chats; DELETE FROM meta; COMMIT;",
        )?;
        self.vector_cache.borrow_mut().clear();
        Ok(())
    }

    pub fn remove_project(&mut self, id: i64) -> Result<()> {
        let tx = self.conn.transaction()?;
        // Chats outlive their project: their messages, citations and attachments
        // stay, they just become global. The FK cascade must never delete them.
        tx.execute(
            "UPDATE chats SET project_id = NULL WHERE project_id = ?1",
            params![id],
        )?;
        tx.execute("DELETE FROM projects WHERE id = ?1", params![id])?;
        tx.execute(
            "DELETE FROM meta WHERE key = ?1",
            params![format!("generation:{id}")],
        )?;
        tx.commit()?;
        self.vector_cache.borrow_mut().clear();
        Ok(())
    }

    pub fn rename_project(&mut self, id: i64, name: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE projects SET name = ?2 WHERE id = ?1",
            params![id, name.trim()],
        )?;
        Ok(())
    }

    /// Moves one chat between scopes. Other chat rows and all message rows are
    /// untouched, so attachments never become project knowledge.
    pub fn set_chat_project(&mut self, chat_id: i64, project_id: Option<i64>) -> Result<bool> {
        let current: Option<Option<i64>> = self
            .conn
            .query_row(
                "SELECT project_id FROM chats WHERE id = ?1",
                params![chat_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(current) = current else {
            return Err(crate::error::Error::Message("chat not found".into()));
        };
        if current == project_id {
            return Ok(false);
        }
        if let Some(id) = project_id {
            let found: Option<i64> = self
                .conn
                .query_row("SELECT id FROM projects WHERE id = ?1", params![id], |row| row.get(0))
                .optional()?;
            if found.is_none() {
                return Err(crate::error::Error::Message("project not found".into()));
            }
        }
        self.conn.execute(
            "UPDATE chats SET project_id = ?2, updated_at = ?3 WHERE id = ?1",
            params![chat_id, project_id, now()],
        )?;
        Ok(true)
    }

    pub fn set_project_status(&mut self, id: i64, status: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE projects SET status = ?2 WHERE id = ?1",
            params![id, status],
        )?;
        Ok(())
    }

    pub fn touch_project(&mut self, id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE projects SET last_opened_at = ?2 WHERE id = ?1",
            params![id, now()],
        )?;
        Ok(())
    }

    /// Cheap skip test: same hash, size and mtime means the file is unchanged.
    pub fn file_meta(&self, project_id: i64, rel_path: &str) -> Result<Option<FileMeta>> {
        Ok(self
            .conn
            .query_row(
                "SELECT hash, size, mtime, status FROM files WHERE project_id = ?1 AND rel_path = ?2",
                params![project_id, rel_path],
                |row| {
                    Ok(FileMeta {
                        hash: row.get(0)?,
                        size: row.get(1)?,
                        mtime: row.get(2)?,
                        status: row.get(3)?,
                    })
                },
            )
            .optional()?)
    }

    /// Replaces the outgoing wiki-links of one file. Targets outside the
    /// project or pointing at an unindexed file are ignored.
    pub fn set_links(&mut self, project_id: i64, source_rel: &str, targets: &[String]) -> Result<()> {
        let source: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM files WHERE project_id = ?1 AND rel_path = ?2",
                params![project_id, source_rel],
                |row| row.get(0),
            )
            .optional()?;
        let Some(source_id) = source else { return Ok(()) };
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM links WHERE source_file_id = ?1", params![source_id])?;
        for target in targets {
            let Some(rel) = crate::parse::links::normalize_link(source_rel, target) else {
                continue;
            };
            let found: Option<i64> = tx
                .query_row(
                    "SELECT id FROM files WHERE project_id = ?1 AND rel_path = ?2",
                    params![project_id, rel],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(target_id) = found {
                tx.execute(
                    "INSERT OR IGNORE INTO links(source_file_id, target_file_id) VALUES (?1, ?2)",
                    params![source_id, target_id],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// All resolved links of a project as (source, target) relative paths.
    pub fn link_edges(&self, project_id: i64) -> Result<Vec<(String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT source.rel_path, target.rel_path FROM links
             JOIN files source ON source.id = links.source_file_id
             JOIN files target ON target.id = links.target_file_id
             WHERE source.project_id = ?1
             ORDER BY source.rel_path, target.rel_path",
        )?;
        let rows = stmt.query_map([project_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// One file, one transaction: chunks, embeddings and the generation bump
    /// either all land or none do.
    pub fn ingest_file(&mut self, project_id: i64, doc: Ingest<'_>) -> Result<i64> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO files(project_id, rel_path, hash, size, mtime, kind, parser, status,
                               error, indexed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'builtin', ?7, ?8, ?9)
             ON CONFLICT(project_id, rel_path) DO UPDATE SET
                 hash = excluded.hash, size = excluded.size, mtime = excluded.mtime,
                 kind = excluded.kind, status = excluded.status, error = excluded.error,
                 indexed_at = excluded.indexed_at",
            params![
                project_id,
                doc.rel_path,
                doc.hash,
                doc.size,
                doc.mtime,
                doc.kind.as_str(),
                doc.status.as_str(),
                doc.error,
                now()
            ],
        )?;
        let file_id: i64 = tx.query_row(
            "SELECT id FROM files WHERE project_id = ?1 AND rel_path = ?2",
            params![project_id, doc.rel_path],
            |row| row.get(0),
        )?;
        tx.execute("DELETE FROM chunks WHERE file_id = ?1", params![file_id])?;
        tx.execute("DELETE FROM links WHERE source_file_id = ?1", params![file_id])?;

        for (chunk, vector) in doc.chunks.iter().zip(doc.vectors.iter()) {
            tx.execute(
                "INSERT INTO chunks(file_id, ordinal, text, tokens, start_line, end_line,
                                    page_start, page_end, locator_kind, locator_start, locator_end)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    file_id,
                    chunk.ordinal,
                    chunk.text,
                    chunk.tokens,
                    chunk.start_line,
                    chunk.end_line,
                    chunk.page_start,
                    chunk.page_end,
                    chunk.locator_kind,
                    chunk.locator_start,
                    chunk.locator_end
                ],
            )?;
            let chunk_id = tx.last_insert_rowid();
            if !vector.is_empty() {
                let norm = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
                let mut bytes = Vec::with_capacity(vector.len() * 4);
                for value in vector {
                    bytes.extend_from_slice(&value.to_le_bytes());
                }
                tx.execute(
                    "INSERT INTO embeddings(chunk_id, model, dim, norm, vec) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![chunk_id, doc.model, doc.dim as i64, norm, bytes],
                )?;
            }
        }

        tx.execute(
            "INSERT INTO meta(key, value) VALUES (?1, '1')
             ON CONFLICT(key) DO UPDATE SET value = CAST(value AS INTEGER) + 1",
            params![format!("generation:{project_id}")],
        )?;
        tx.commit()?;
        Ok(file_id)
    }

    /// Drops rows for files that no longer exist on disk.
    pub fn prune_files(&mut self, project_id: i64, keep: &[String]) -> Result<usize> {
        let existing: Vec<String> = {
            let mut stmt = self
                .conn
                .prepare("SELECT rel_path FROM files WHERE project_id = ?1")?;
            let rows = stmt.query_map(params![project_id], |row| row.get(0))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        let keep: HashSet<&str> = keep.iter().map(String::as_str).collect();
        let stale: Vec<String> = existing
            .into_iter()
            .filter(|path| !keep.contains(path.as_str()))
            .collect();
        if stale.is_empty() {
            return Ok(0);
        }
        let tx = self.conn.transaction()?;
        for path in &stale {
            tx.execute(
                "DELETE FROM files WHERE project_id = ?1 AND rel_path = ?2",
                params![project_id, path],
            )?;
        }
        tx.execute(
            "INSERT INTO meta(key, value) VALUES (?1, '1')
             ON CONFLICT(key) DO UPDATE SET value = CAST(value AS INTEGER) + 1",
            params![format!("generation:{project_id}")],
        )?;
        tx.commit()?;
        Ok(stale.len())
    }

    pub fn generation(&self, project_id: i64) -> Result<i64> {
        let value: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key = ?1",
                params![format!("generation:{project_id}")],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value.and_then(|v| v.parse().ok()).unwrap_or(0))
    }

    pub fn chunk_count(&self, project_id: i64) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM chunks c JOIN files f ON f.id = c.file_id
             WHERE f.project_id = ?1",
            params![project_id],
            |row| row.get(0),
        )?)
    }

    /// Which embedders produced this project's vectors. A mismatch with the
    /// active model means every file must be re-embedded.
    pub fn embedding_models(&self, project_id: i64) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT DISTINCT e.model FROM embeddings e
                 JOIN chunks c ON c.id = e.chunk_id
                 JOIN files f ON f.id = c.file_id
                 WHERE f.project_id = ?1",
            )?;
        let rows = stmt.query_map(params![project_id], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// FTS only. The caller passes an already sanitized MATCH expression.
    pub fn search_fts(&self, project_id: Option<i64>, query: &str, limit: u32) -> Result<Vec<Hit>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.text, c.locator_kind, c.locator_start, c.locator_end,
                    f.project_id, f.rel_path, p.name, bm25(chunks_fts) AS rank
             FROM chunks_fts
             JOIN chunks c ON c.id = chunks_fts.rowid
             JOIN files f ON f.id = c.file_id
             JOIN projects p ON p.id = f.project_id
             WHERE chunks_fts MATCH ?1 AND (?2 IS NULL OR f.project_id = ?2)
             ORDER BY rank
             LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![query, project_id, limit], |row| {
            let kind: String = row.get(2)?;
            let start: i64 = row.get(3)?;
            let end: i64 = row.get(4)?;
            let locator = locator_text(&kind, start, end);
            let rank: f64 = row.get(8)?;
            Ok(Hit {
                chunk_id: row.get(0)?,
                text: row.get(1)?,
                locator,
                project_id: row.get(5)?,
                rel_path: row.get(6)?,
                project_name: row.get(7)?,
                score: (-rank) as f32,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn create_chat(&mut self, project_id: Option<i64>, title: &str) -> Result<Chat> {
        let timestamp = now();
        self.conn.execute(
            "INSERT INTO chats (project_id, title, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?3)",
            params![project_id, title, timestamp],
        )?;
        let id = self.conn.last_insert_rowid();
        Ok(Chat {
            id,
            project_id,
            title: title.to_string(),
            created_at: timestamp,
            updated_at: timestamp,
            settings_json: None,
        })
    }

    pub fn chats(&self) -> Result<Vec<Chat>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, title, created_at, updated_at, settings_json
             FROM chats ORDER BY updated_at DESC, id DESC",
        )?;
        let rows = stmt.query_map([], chat_from_row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn set_chat_settings(&mut self, id: i64, settings: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE chats SET settings_json = ?1, updated_at = ?2 WHERE id = ?3",
            params![settings, now(), id],
        )?;
        Ok(())
    }

    pub fn chat(&self, id: i64) -> Result<Option<Chat>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, project_id, title, created_at, updated_at, settings_json
                 FROM chats WHERE id = ?1",
                params![id],
                chat_from_row,
            )
            .optional()?)
    }

    pub fn rename_chat(&mut self, id: i64, title: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE chats SET title = ?1, updated_at = ?2 WHERE id = ?3",
            params![title, now(), id],
        )?;
        Ok(())
    }

    pub fn delete_chat(&mut self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM chats WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn touch_chat(&mut self, id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE chats SET updated_at = ?1 WHERE id = ?2",
            params![now(), id],
        )?;
        Ok(())
    }

    pub fn messages(&self, chat_id: i64) -> Result<Vec<StoredMessage>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, chat_id, role, content, reasoning, created_at, model,
                    tokens_in, tokens_out, citations_json, error, duration_ms, attachments_json
             FROM messages WHERE chat_id = ?1 ORDER BY id ASC",
        )?;
        let rows = stmt.query_map(params![chat_id], message_from_row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Only the newest rows, in chronological order. A long chat must not make
    /// every question read its entire history.
    pub fn recent_messages(&self, chat_id: i64, limit: u32) -> Result<Vec<StoredMessage>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, chat_id, role, content, reasoning, created_at, model,
                    tokens_in, tokens_out, citations_json, error, duration_ms, attachments_json
             FROM messages WHERE chat_id = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let mut rows: Vec<StoredMessage> = stmt
            .query_map(params![chat_id, limit], message_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.reverse();
        Ok(rows)
    }

    pub fn add_message(&mut self, chat_id: i64, message: NewMessage) -> Result<StoredMessage> {
        let timestamp = now();
        self.conn.execute(
            "INSERT INTO messages
             (chat_id, role, content, reasoning, created_at, model,
              tokens_in, tokens_out, citations_json, error, duration_ms, attachments_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                chat_id,
                message.role,
                message.content,
                message.reasoning,
                timestamp,
                message.model,
                message.tokens_in,
                message.tokens_out,
                message.citations_json,
                message.error,
                message.duration_ms,
                message.attachments_json,
            ],
        )?;
        Ok(StoredMessage {
            id: self.conn.last_insert_rowid(),
            chat_id,
            role: message.role,
            content: message.content,
            reasoning: message.reasoning,
            created_at: timestamp,
            model: message.model,
            tokens_in: message.tokens_in,
            tokens_out: message.tokens_out,
            citations_json: message.citations_json,
            error: message.error,
            duration_ms: message.duration_ms,
            attachments_json: message.attachments_json,
        })
    }

    pub fn delete_message(&mut self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM messages WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Editing a question drops it and everything the model answered after it.
    pub fn truncate_messages_from(&mut self, chat_id: i64, message_id: i64) -> Result<usize> {
        Ok(self.conn.execute(
            "DELETE FROM messages WHERE chat_id = ?1 AND id >= ?2",
            params![chat_id, message_id],
        )?)
    }

    /// Regenerate drops the last answer only; the user question stays.
    pub fn delete_last_assistant(&mut self, chat_id: i64) -> Result<usize> {
        Ok(self.conn.execute(
            "DELETE FROM messages WHERE id = (
                 SELECT id FROM messages WHERE chat_id = ?1 AND role = 'assistant'
                 ORDER BY id DESC LIMIT 1)",
            params![chat_id],
        )?)
    }

    /// All embeddings of one project for the active model, decoded once per
    /// generation. Brute-force cosine over this cache is fine for personal
    /// corpora; a vector DB stays out of scope.
    pub fn vector_rows(
        &self,
        project_id: i64,
        model: &str,
        dim: usize,
    ) -> Result<Arc<Vec<VectorRow>>> {
        let generation = self.generation(project_id)?;
        if let Some(entry) = self.vector_cache.borrow().get(&project_id) {
            if entry.generation == generation && entry.model == model && entry.dim == dim {
                return Ok(entry.rows.clone());
            }
        }

        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.text, c.locator_kind, c.locator_start, c.locator_end,
                    f.project_id, f.rel_path, p.name, e.vec, e.norm
             FROM embeddings e
             JOIN chunks c ON c.id = e.chunk_id
             JOIN files f ON f.id = c.file_id
             JOIN projects p ON p.id = f.project_id
             WHERE f.project_id = ?1 AND e.model = ?2 AND e.dim = ?3",
        )?;
        let rows = stmt.query_map(params![project_id, model, dim as i64], |row| {
            let kind: String = row.get(2)?;
            let start: i64 = row.get(3)?;
            let end: i64 = row.get(4)?;
            let locator = locator_text(&kind, start, end);
            let bytes: Vec<u8> = row.get(8)?;
            let values = bytes
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect();
            Ok(VectorRow {
                hit: Hit {
                    chunk_id: row.get(0)?,
                    text: row.get(1)?,
                    locator,
                    project_id: row.get(5)?,
                    rel_path: row.get(6)?,
                    project_name: row.get(7)?,
                    score: 0.0,
                },
                values,
                norm: row.get(9)?,
            })
        })?;
        let rows = Arc::new(rows.collect::<rusqlite::Result<Vec<_>>>()?);
        self.vector_cache.borrow_mut().insert(
            project_id,
            VectorCacheEntry {
                generation,
                model: model.to_string(),
                dim,
                rows: rows.clone(),
            },
        );
        Ok(rows)
    }
}

fn row_to_project(row: &rusqlite::Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: row.get(0)?,
        path: row.get(1)?,
        name: row.get(2)?,
        added_at: row.get(3)?,
        last_opened_at: row.get(4)?,
        status: row.get(5)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(text: &str) -> Chunk {
        Chunk {
            ordinal: 0,
            text: text.into(),
            tokens: 3,
            start_line: Some(1),
            end_line: Some(1),
            page_start: None,
            page_end: None,
            locator_kind: "line",
            locator_start: 1,
            locator_end: 1,
        }
    }

    #[test]
    fn ingests_and_searches_text() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir(&root).unwrap();
        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let project = db.add_project(&root, "demo").unwrap();
        let chunks = vec![chunk("the deploy script waits for the health check")];
        db.ingest_file(
            project.id,
            Ingest {
                rel_path: "runbook.md",
                hash: "abc",
                size: 10,
                mtime: 1,
                kind: FileKind::Markdown,
                status: FileStatus::Indexed,
                error: None,
                chunks: &chunks,
                vectors: vec![Vec::new()],
                model: "fake",
                dim: 0,
            },
        )
        .unwrap();
        assert_eq!(db.chunk_count(project.id).unwrap(), 1);
        let hits = db.search_fts(Some(project.id), "deploy OR health", 5).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rel_path, "runbook.md");
        // Re-ingest replaces chunks instead of duplicating them.
        db.ingest_file(
            project.id,
            Ingest {
                rel_path: "runbook.md",
                hash: "def",
                size: 11,
                mtime: 2,
                kind: FileKind::Markdown,
                status: FileStatus::Indexed,
                error: None,
                chunks: &chunks,
                vectors: vec![Vec::new()],
                model: "fake",
                dim: 0,
            },
        )
        .unwrap();
        assert_eq!(db.chunk_count(project.id).unwrap(), 1);
    }

    #[test]
    fn stores_only_resolved_wiki_links() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir(&root).unwrap();
        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let project = db.add_project(&root, "demo").unwrap();
        let chunks = vec![chunk("text")];
        for rel in ["a.md", "b.md"] {
            db.ingest_file(
                project.id,
                Ingest {
                    rel_path: rel,
                    hash: "h",
                    size: 1,
                    mtime: 1,
                    kind: FileKind::Markdown,
                    status: FileStatus::Indexed,
                    error: None,
                    chunks: &chunks,
                    vectors: vec![Vec::new()],
                    model: "fake",
                    dim: 0,
                },
            )
            .unwrap();
        }
        db.set_links(
            project.id,
            "a.md",
            &["b".to_string(), "missing".to_string(), "../outside".to_string()],
        )
        .unwrap();
        assert_eq!(
            db.link_edges(project.id).unwrap(),
            vec![("a.md".to_string(), "b.md".to_string())]
        );
        db.set_links(project.id, "a.md", &[]).unwrap();
        assert!(db.link_edges(project.id).unwrap().is_empty());
    }

    #[test]
    fn prunes_deleted_files_and_bumps_generation() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let project = db.add_project(dir.path(), "demo").unwrap();
        let chunks = [chunk("keep me")];
        db.ingest_file(
            project.id,
            Ingest {
                rel_path: "gone.md",
                hash: "a",
                size: 1,
                mtime: 1,
                kind: FileKind::Markdown,
                status: FileStatus::Indexed,
                error: None,
                chunks: &chunks,
                vectors: vec![Vec::new()],
                model: "fake",
                dim: 0,
            },
        )
        .unwrap();
        let before = db.generation(project.id).unwrap();
        assert_eq!(db.prune_files(project.id, &[]).unwrap(), 1);
        assert!(db.generation(project.id).unwrap() > before);
        assert_eq!(db.chunk_count(project.id).unwrap(), 0);
    }

    #[test]
    fn chats_and_messages_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let chat = db.create_chat(None, "First question").unwrap();
        assert_eq!(db.chats().unwrap().len(), 1);

        db.add_message(
            chat.id,
            NewMessage {
                role: "user".into(),
                content: "hi".into(),
                ..Default::default()
            },
        )
        .unwrap();
        db.add_message(
            chat.id,
            NewMessage {
                role: "assistant".into(),
                content: "yo".into(),
                model: Some("m".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(db.messages(chat.id).unwrap().len(), 2);
        assert_eq!(db.delete_last_assistant(chat.id).unwrap(), 1);
        assert_eq!(db.messages(chat.id).unwrap().len(), 1);

        db.rename_chat(chat.id, "Renamed").unwrap();
        assert_eq!(db.chat(chat.id).unwrap().unwrap().title, "Renamed");
        db.delete_chat(chat.id).unwrap();
        assert!(db.messages(chat.id).unwrap().is_empty());
        assert!(db.chats().unwrap().is_empty());
    }

    #[test]
    fn recent_messages_are_bounded_and_chronological() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let chat = db.create_chat(None, "Long").unwrap();
        for content in ["one", "two", "three", "four"] {
            db.add_message(chat.id, NewMessage { role: "user".into(), content: content.into(), ..Default::default() }).unwrap();
        }
        let recent = db.recent_messages(chat.id, 2).unwrap();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].content, "three");
        assert_eq!(recent[1].content, "four");
    }

    #[test]
    fn files_are_listed_and_reset_clears_every_owner() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let project = db.add_project(dir.path(), "demo").unwrap();
        db.ingest_file(
            project.id,
            Ingest {
                rel_path: "a.md",
                hash: "a",
                size: 1,
                mtime: 1,
                kind: FileKind::Markdown,
                status: FileStatus::Indexed,
                error: None,
                chunks: &[chunk("hello")],
                vectors: vec![Vec::new()],
                model: "fake",
                dim: 0,
            },
        )
        .unwrap();
        let files = db.files(project.id).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].rel_path, "a.md");
        assert_eq!(files[0].status, "indexed");

        db.create_chat(Some(project.id), "chat").unwrap();
        db.reset_data().unwrap();
        assert!(db.projects().unwrap().is_empty());
        assert!(db.chats().unwrap().is_empty());
        assert!(db.files(project.id).unwrap().is_empty());
    }

    #[test]
    fn clears_a_stale_indexing_status_on_open() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        {
            let mut db = Db::open(&path).unwrap();
            let project = db.add_project(dir.path(), "demo").unwrap();
            db.set_project_status(project.id, "indexing").unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.projects().unwrap()[0].status, "idle");
    }

    #[test]
    fn deletes_cascade_on_project_removal() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let project = db.add_project(dir.path(), "demo").unwrap();
        db.ingest_file(
            project.id,
            Ingest {
                rel_path: "a.md",
                hash: "a",
                size: 1,
                mtime: 1,
                kind: FileKind::Markdown,
                status: FileStatus::Indexed,
                error: None,
                chunks: &[chunk("hello")],
                vectors: vec![Vec::new()],
                model: "fake",
                dim: 0,
            },
        )
        .unwrap();
        db.remove_project(project.id).unwrap();
        assert_eq!(db.chunk_count(project.id).unwrap(), 0);
        assert!(db.projects().unwrap().is_empty());
    }

    #[test]
    fn second_connection_sees_commits_duration_and_deletes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        let mut writer = Db::open(&path).unwrap();
        let reader = Db::connect(&path).unwrap();
        let chat = writer.create_chat(None, "demo").unwrap();
        let user = writer
            .add_message(
                chat.id,
                NewMessage {
                    role: "user".into(),
                    content: "hi".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        writer
            .add_message(
                chat.id,
                NewMessage {
                    role: "assistant".into(),
                    content: "hello".into(),
                    duration_ms: Some(1234),
                    ..Default::default()
                },
            )
            .unwrap();
        let messages = reader.messages(chat.id).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[1].duration_ms, Some(1234));
        writer.delete_message(user.id).unwrap();
        assert_eq!(reader.messages(chat.id).unwrap().len(), 1);
    }

    #[test]
    fn moving_a_chat_keeps_messages_citations_and_attachments() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let root = dir.path().join("a");
        std::fs::create_dir(&root).unwrap();
        let a = db.add_project(&root, "a").unwrap();
        let root_b = dir.path().join("b");
        std::fs::create_dir(&root_b).unwrap();
        let b = db.add_project(&root_b, "b").unwrap();
        let chat = db.create_chat(None, "global").unwrap();
        db.add_message(
            chat.id,
            NewMessage {
                role: "user".into(),
                content: "q".into(),
                attachments_json: Some(r#"["/tmp/note.md"]"#.into()),
                ..Default::default()
            },
        )
        .unwrap();
        db.add_message(
            chat.id,
            NewMessage {
                role: "assistant".into(),
                content: "a [1]".into(),
                citations_json: Some(r#"[{"index":1,"chunkId":7}]"#.into()),
                ..Default::default()
            },
        )
        .unwrap();
        let before = db.messages(chat.id).unwrap();
        let indexed_before = db.files(a.id).unwrap().len() + db.files(b.id).unwrap().len();

        assert!(db.set_chat_project(chat.id, Some(a.id)).unwrap());
        assert!(db.set_chat_project(chat.id, Some(b.id)).unwrap());
        assert!(db.set_chat_project(chat.id, None).unwrap());
        assert!(!db.set_chat_project(chat.id, None).unwrap());
        assert!(db.set_chat_project(chat.id, Some(9999)).is_err());
        assert!(db.set_chat_project(9999, Some(a.id)).is_err());

        let after = db.messages(chat.id).unwrap();
        assert_eq!(after.len(), before.len());
        assert_eq!(after[0].attachments_json, before[0].attachments_json);
        assert_eq!(after[1].citations_json, before[1].citations_json);
        assert_eq!(db.chat(chat.id).unwrap().unwrap().project_id, None);
        assert_eq!(db.files(a.id).unwrap().len() + db.files(b.id).unwrap().len(), indexed_before);
    }

    #[test]
    fn removing_a_project_keeps_its_chats_global() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let project = db.add_project(dir.path(), "demo").unwrap();
        let chat = db.create_chat(Some(project.id), "project chat").unwrap();
        db.add_message(
            chat.id,
            NewMessage {
                role: "user".into(),
                content: "kept".into(),
                ..Default::default()
            },
        )
        .unwrap();
        db.remove_project(project.id).unwrap();
        let moved = db.chat(chat.id).unwrap().unwrap();
        assert_eq!(moved.project_id, None);
        assert_eq!(db.messages(chat.id).unwrap()[0].content, "kept");
    }

    #[test]
    fn truncating_a_question_drops_only_what_came_after_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let chat = db.create_chat(None, "edit").unwrap();
        let keep = db
            .add_message(
                chat.id,
                NewMessage {
                    role: "user".into(),
                    content: "first".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        let edited = db
            .add_message(
                chat.id,
                NewMessage {
                    role: "user".into(),
                    content: "second".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        db.add_message(
            chat.id,
            NewMessage {
                role: "assistant".into(),
                content: "answer".into(),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(db.truncate_messages_from(chat.id, edited.id).unwrap(), 2);
        let left = db.messages(chat.id).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, keep.id);
    }

    #[test]
    fn migrates_v1_messages_table() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v1.db");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "PRAGMA user_version = 1;
             CREATE TABLE messages(id INTEGER PRIMARY KEY, chat_id INTEGER, role TEXT);",
        )
        .unwrap();
        drop(conn);
        let db = Db::connect(&path).unwrap();
        let version: i64 = db
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 4);
    }
}

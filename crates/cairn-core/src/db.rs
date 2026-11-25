use crate::model::{Chunk, Edge, LocatorKind};
use rusqlite::{params, Connection, OptionalExtension, Result as SqlResult};
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, DbError>;

const SCHEMA: &str = r#"
PRAGMA journal_mode=WAL;
PRAGMA foreign_keys=ON;

CREATE TABLE IF NOT EXISTS projects (
    id    INTEGER PRIMARY KEY,
    path  TEXT NOT NULL UNIQUE,
    name  TEXT NOT NULL,
    added_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE TABLE IF NOT EXISTS files (
    id       INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    rel_path TEXT NOT NULL,
    hash     TEXT NOT NULL,
    size     INTEGER NOT NULL,
    mtime    INTEGER NOT NULL,
    kind     TEXT NOT NULL,
    parser   TEXT NOT NULL,
    status   TEXT NOT NULL,
    error    TEXT,
    UNIQUE(project_id, rel_path)
);

CREATE TABLE IF NOT EXISTS chunks (
    id          INTEGER PRIMARY KEY,
    file_id     INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    ordinal     INTEGER NOT NULL,
    text        TEXT NOT NULL,
    tokens      INTEGER NOT NULL,
    start_line  INTEGER,
    end_line    INTEGER,
    page_start  INTEGER,
    page_end    INTEGER,
    locator_kind TEXT NOT NULL,
    locator_start INTEGER,
    locator_end  INTEGER
);
CREATE INDEX IF NOT EXISTS chunks_file ON chunks(file_id, ordinal);

CREATE VIRTUAL TABLE IF NOT EXISTS chunks_fts USING fts5(
    text, content='chunks', content_rowid='id',
    tokenize = 'unicode61 remove_diacritics 2 tokenchars ''_'''
);
CREATE TRIGGER IF NOT EXISTS chunks_ai AFTER INSERT ON chunks BEGIN
    INSERT INTO chunks_fts(rowid, text) VALUES (new.id, new.text);
END;
CREATE TRIGGER IF NOT EXISTS chunks_ad AFTER DELETE ON chunks BEGIN
    INSERT INTO chunks_fts(chunks_fts, rowid, text) VALUES('delete', old.id, old.text);
END;
CREATE TRIGGER IF NOT EXISTS chunks_au AFTER UPDATE ON chunks BEGIN
    INSERT INTO chunks_fts(chunks_fts, rowid, text) VALUES('delete', old.id, old.text);
    INSERT INTO chunks_fts(rowid, text) VALUES (new.id, new.text);
END;

CREATE TABLE IF NOT EXISTS embeddings (
    chunk_id INTEGER PRIMARY KEY REFERENCES chunks(id) ON DELETE CASCADE,
    model    TEXT NOT NULL,
    dim      INTEGER NOT NULL,
    norm     REAL NOT NULL,
    vec      BLOB NOT NULL
);

CREATE TABLE IF NOT EXISTS edges (
    id          INTEGER PRIMARY KEY,
    project_id  INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    src_file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    dst_path    TEXT NOT NULL,
    dst_file_id INTEGER REFERENCES files(id) ON DELETE SET NULL,
    kind        TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS edges_project ON edges(project_id);

CREATE TABLE IF NOT EXISTS meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

pub struct Db {
    conn: Connection,
}

pub const SCHEMA_VERSION: i64 = 2;

const CHAT_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS chats (
    id         INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title      TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    updated_at INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE INDEX IF NOT EXISTS chats_project ON chats(project_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS messages (
    id         INTEGER PRIMARY KEY,
    chat_id    INTEGER NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    role       TEXT NOT NULL,
    text       TEXT NOT NULL,
    citations_json TEXT NOT NULL DEFAULT '[]',
    citations_validated INTEGER NOT NULL DEFAULT 0,
    incomplete INTEGER NOT NULL DEFAULT 0,
    reasoning  TEXT NOT NULL DEFAULT '',
    tokens_in  INTEGER,
    tokens_out INTEGER,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE INDEX IF NOT EXISTS messages_chat ON messages(chat_id, id);
"#;

#[derive(Debug, Clone, serde::Serialize)]
pub struct ChatRow {
    pub id: i64,
    pub project_id: i64,
    pub title: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MessageRow {
    pub id: i64,
    pub role: String,
    pub text: String,
    pub citations: Vec<crate::model::Citation>,
    pub citations_validated: bool,
    pub incomplete: bool,
    pub reasoning: String,
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct NewMessage<'a> {
    pub role: &'a str,
    pub text: &'a str,
    pub citations: &'a [crate::model::Citation],
    pub citations_validated: bool,
    pub incomplete: bool,
    pub reasoning: &'a str,
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ProjectRow {
    pub id: i64,
    pub path: String,
    pub name: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FileView {
    pub rel_path: String,
    pub status: String,
    pub kind: String,
    pub error: Option<String>,
    pub chunks: usize,
}

#[derive(Debug, Clone)]
pub struct FileRow {
    pub id: i64,
    pub hash: String,
    pub size: i64,
    pub mtime: i64,
    pub parser: String,
}

impl Db {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(SCHEMA)?;
        migrate(&conn)?;
        Ok(Self { conn })
    }

    pub fn in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA)?;
        migrate(&conn)?;
        Ok(Self { conn })
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn ensure_project(&self, root: &Path) -> Result<i64> {
        let canonical = std::fs::canonicalize(root)?;
        let path = canonical.to_string_lossy();
        let name = canonical
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string());
        self.conn.execute(
            "INSERT INTO projects(path, name) VALUES(?1, ?2) ON CONFLICT(path) DO NOTHING",
            params![path, name],
        )?;
        Ok(self.conn.query_row(
            "SELECT id FROM projects WHERE path=?1",
            params![path],
            |row| row.get(0),
        )?)
    }

    pub fn file(&self, project_id: i64, rel_path: &str) -> Result<Option<FileRow>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, hash, size, mtime, parser FROM files WHERE project_id=?1 AND rel_path=?2",
                params![project_id, rel_path],
                |row| {
                    Ok(FileRow {
                        id: row.get(0)?,
                        hash: row.get(1)?,
                        size: row.get(2)?,
                        mtime: row.get(3)?,
                        parser: row.get(4)?,
                    })
                },
            )
            .optional()?)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_file(
        &self,
        project_id: i64,
        rel_path: &str,
        hash: &str,
        size: i64,
        mtime: i64,
        kind: &str,
        parser: &str,
        status: &str,
        error: Option<&str>,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO files(project_id, rel_path, hash, size, mtime, kind, parser, status, error)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)
             ON CONFLICT(project_id, rel_path) DO UPDATE SET
               hash=excluded.hash, size=excluded.size, mtime=excluded.mtime,
               kind=excluded.kind, parser=excluded.parser, status=excluded.status,
               error=excluded.error",
            params![
                project_id, rel_path, hash, size, mtime, kind, parser, status, error
            ],
        )?;
        Ok(self.conn.query_row(
            "SELECT id FROM files WHERE project_id=?1 AND rel_path=?2",
            params![project_id, rel_path],
            |row| row.get(0),
        )?)
    }

    /// Replaces a file's chunks and vectors. Triggers keep FTS5 in sync.
    pub fn replace_content(
        &self,
        file_id: i64,
        chunks: &[Chunk],
        vectors: &[Vec<f32>],
        model: &str,
        dim: usize,
    ) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM chunks WHERE file_id=?1", params![file_id])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO chunks(file_id, ordinal, text, tokens, start_line, end_line,
                                    page_start, page_end, locator_kind, locator_start, locator_end)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            )?;
            for (i, chunk) in chunks.iter().enumerate() {
                stmt.execute(params![
                    file_id,
                    i as i64,
                    chunk.text,
                    chunk.tokens as i64,
                    chunk.start_line.map(|n| n as i64),
                    chunk.end_line.map(|n| n as i64),
                    chunk.page_start.map(|n| n as i64),
                    chunk.page_end.map(|n| n as i64),
                    chunk.locator_kind.as_str(),
                    chunk.locator_start.map(|n| n as i64),
                    chunk.locator_end.map(|n| n as i64),
                ])?;
            }
        }
        let ids: Vec<i64> = {
            let mut stmt = tx.prepare("SELECT id FROM chunks WHERE file_id=?1 ORDER BY ordinal")?;
            stmt.query_map(params![file_id], |row| row.get(0))?
                .collect::<SqlResult<_>>()?
        };
        {
            let mut stmt = tx.prepare(
                "INSERT INTO embeddings(chunk_id, model, dim, norm, vec) VALUES(?1,?2,?3,?4,?5)",
            )?;
            for (id, vec) in ids.iter().zip(vectors.iter()) {
                let norm = vec.iter().map(|x| x * x).sum::<f32>().sqrt();
                let bytes: Vec<u8> = vec.iter().flat_map(|x| x.to_le_bytes()).collect();
                stmt.execute(params![id, model, dim as i64, norm, bytes])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn clear_content(&self, file_id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM chunks WHERE file_id=?1", params![file_id])?;
        Ok(())
    }

    pub fn set_edges(&self, project_id: i64, file_id: i64, edges: &[Edge]) -> Result<()> {
        self.conn
            .execute("DELETE FROM edges WHERE src_file_id=?1", params![file_id])?;
        let mut stmt = self.conn.prepare(
            "INSERT INTO edges(project_id, src_file_id, dst_path, kind) VALUES(?1,?2,?3,?4)",
        )?;
        for edge in edges {
            stmt.execute(params![
                project_id,
                file_id,
                edge.dst_path,
                edge.kind.as_str()
            ])?;
        }
        Ok(())
    }

    /// Resolves stored paths against current files. Called after an index pass,
    /// so a newly added target lights up edges created earlier.
    pub fn resolve_edges(&self, project_id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE edges SET dst_file_id = (
                SELECT f.id FROM files f
                WHERE f.project_id=edges.project_id
                  AND (f.rel_path = edges.dst_path OR f.rel_path = edges.dst_path || '.md'
                       OR f.rel_path = 'docs/' || edges.dst_path || '.md')
                LIMIT 1
             ) WHERE project_id=?1",
            params![project_id],
        )?;
        Ok(())
    }

    pub fn bump_generation(&self, project_id: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO meta(key,value) VALUES('generation:' || ?1, '1')
             ON CONFLICT(key) DO UPDATE SET value = CAST(value AS INTEGER) + 1",
            params![project_id],
        )?;
        Ok(())
    }

    /// Reset = forget every file of the project and bump the generation, so the
    /// vector cache and any in-flight reader drop their rows.
    pub fn clear_project(&self, project_id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM files WHERE project_id=?1",
            params![project_id],
        )?;
        self.bump_generation(project_id)
    }

    /// Run after a reset or a large delete; returns the file size afterwards.
    pub fn vacuum(&self, path: &Path) -> Result<u64> {
        self.conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")?;
        Ok(std::fs::metadata(path).map(|m| m.len()).unwrap_or(0))
    }

    pub fn generation(&self, project_id: i64) -> Result<i64> {
        let value: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key='generation:' || ?1",
                params![project_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value.and_then(|v| v.parse().ok()).unwrap_or(0))
    }

    pub fn load_vectors(
        &self,
        project_id: i64,
        model: &str,
        dim: usize,
    ) -> Result<Vec<(i64, Vec<f32>, f32)>> {
        let mut stmt = self.conn.prepare(
            "SELECT e.chunk_id, e.vec, e.norm FROM embeddings e
             JOIN chunks c ON c.id=e.chunk_id
             JOIN files f ON f.id=c.file_id
             WHERE f.project_id=?1 AND e.model=?2 AND e.dim=?3",
        )?;
        let rows = stmt.query_map(params![project_id, model, dim as i64], |row| {
            let id: i64 = row.get(0)?;
            let bytes: Vec<u8> = row.get(1)?;
            let norm: f32 = row.get(2)?;
            let vec = bytes
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect();
            Ok((id, vec, norm))
        })?;
        Ok(rows.collect::<SqlResult<_>>()?)
    }

    pub fn fetch_chunks(&self, ids: &[i64]) -> Result<Vec<crate::model::ChunkRow>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = vec!["?"; ids.len()].join(",");
        let sql = format!(
            "SELECT c.id, c.file_id, f.rel_path, c.ordinal, c.text,
                    c.page_start, c.page_end, c.locator_kind, c.locator_start, c.locator_end,
                    c.start_line, c.end_line
             FROM chunks c JOIN files f ON f.id=c.file_id
             WHERE c.id IN ({placeholders})"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let params: Vec<&dyn rusqlite::ToSql> =
            ids.iter().map(|id| id as &dyn rusqlite::ToSql).collect();
        let rows = stmt.query_map(params.as_slice(), |row| {
            let page_start: Option<i64> = row.get(5)?;
            let page_end: Option<i64> = row.get(6)?;
            let loc_start: Option<i64> = row.get(8)?;
            let loc_end: Option<i64> = row.get(9)?;
            let line_start: Option<i64> = row.get(10)?;
            let line_end: Option<i64> = row.get(11)?;
            let kind = LocatorKind::parse(&row.get::<_, String>(7)?);
            let locator = kind.label(
                page_start.map(|n| n as usize),
                page_end.map(|n| n as usize),
                line_start.map(|n| n as usize),
                line_end.map(|n| n as usize),
                loc_start.map(|n| n as usize),
                loc_end.map(|n| n as usize),
            );
            Ok(crate::model::ChunkRow {
                id: row.get(0)?,
                file_id: row.get(1)?,
                rel_path: row.get(2)?,
                ordinal: row.get(3)?,
                text: row.get(4)?,
                page_start: page_start.map(|n| n as usize),
                page_end: page_end.map(|n| n as usize),
                locator,
            })
        })?;
        Ok(rows.collect::<SqlResult<_>>()?)
    }

    /// BM25 over sanitised, OR-joined tokens. `rowid` is the chunk id because
    /// chunks_fts is an external-content table over `chunks`.
    pub fn fts_search(&self, match_query: &str, limit: usize) -> Result<Vec<(i64, f64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT rowid, bm25(chunks_fts) AS rank FROM chunks_fts
             WHERE chunks_fts MATCH ?1 ORDER BY rank LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![match_query, limit as i64], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
        Ok(rows.collect::<SqlResult<_>>()?)
    }

    pub fn linked_file_ids(&self, project_id: i64, file_ids: &[i64]) -> Result<Vec<i64>> {
        if file_ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = vec!["?"; file_ids.len()].join(",");
        let sql = format!(
            "SELECT DISTINCT dst_file_id FROM edges
             WHERE project_id=? AND src_file_id IN ({placeholders})
               AND dst_file_id IS NOT NULL
             UNION
             SELECT DISTINCT src_file_id FROM edges
             WHERE project_id=? AND dst_file_id IN ({placeholders})
               AND kind IN ('link','wikilink','image') LIMIT 8"
        );
        let mut params: Vec<i64> = vec![project_id];
        params.extend_from_slice(file_ids);
        params.push(project_id);
        params.extend_from_slice(file_ids);
        let refs: Vec<&dyn rusqlite::ToSql> =
            params.iter().map(|v| v as &dyn rusqlite::ToSql).collect();
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(refs.as_slice(), |row| row.get(0))?;
        Ok(rows.collect::<SqlResult<_>>()?)
    }

    /// (neighbour_file_id, source_file_id) for outgoing links and backlinks.
    /// The caller discounts the source score to rank graph-expanded chunks
    /// inside the RRF fusion instead of appending them after top-k.
    pub fn edge_pairs(&self, project_id: i64, src_file_ids: &[i64]) -> Result<Vec<(i64, i64)>> {
        if src_file_ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = vec!["?"; src_file_ids.len()].join(",");
        let sql = format!(
            "SELECT dst_file_id AS neighbour, src_file_id AS source FROM edges
             WHERE project_id=? AND src_file_id IN ({placeholders})
               AND dst_file_id IS NOT NULL AND kind IN ('link','wikilink','image')
             UNION
             SELECT src_file_id AS neighbour, dst_file_id AS source FROM edges
             WHERE project_id=? AND dst_file_id IN ({placeholders})
               AND src_file_id IS NOT NULL AND kind IN ('link','wikilink','image')"
        );
        let mut params: Vec<i64> = vec![project_id];
        params.extend_from_slice(src_file_ids);
        params.push(project_id);
        params.extend_from_slice(src_file_ids);
        let refs: Vec<&dyn rusqlite::ToSql> =
            params.iter().map(|v| v as &dyn rusqlite::ToSql).collect();
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(refs.as_slice(), |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<SqlResult<_>>()?)
    }

    pub fn chunk_ids_for_files(&self, file_ids: &[i64]) -> Result<Vec<i64>> {
        if file_ids.is_empty() {
            return Ok(Vec::new());
        }
        let placeholders = vec!["?"; file_ids.len()].join(",");
        let sql = format!("SELECT id FROM chunks WHERE file_id IN ({placeholders})");
        let mut stmt = self.conn.prepare(&sql)?;
        let refs: Vec<&dyn rusqlite::ToSql> = file_ids
            .iter()
            .map(|v| v as &dyn rusqlite::ToSql)
            .collect();
        let rows = stmt.query_map(refs.as_slice(), |row| row.get(0))?;
        Ok(rows.collect::<SqlResult<_>>()?)
    }

    pub fn orphan_file_ids(&self, project_id: i64, keep: &[i64]) -> Result<Vec<i64>> {
        if keep.is_empty() {
            let mut stmt = self
                .conn
                .prepare("SELECT id FROM files WHERE project_id=?1")?;
            return Ok(stmt
                .query_map(params![project_id], |row| row.get(0))?
                .collect::<SqlResult<_>>()?);
        }
        let placeholders = vec!["?"; keep.len()].join(",");
        let sql = format!(
            "SELECT id FROM files WHERE project_id=?1 AND id NOT IN ({placeholders})"
        );
        let mut params: Vec<i64> = vec![project_id];
        params.extend_from_slice(keep);
        let refs: Vec<&dyn rusqlite::ToSql> =
            params.iter().map(|v| v as &dyn rusqlite::ToSql).collect();
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(refs.as_slice(), |row| row.get(0))?;
        Ok(rows.collect::<SqlResult<_>>()?)
    }

    pub fn delete_files(&self, ids: &[i64]) -> Result<()> {
        for id in ids {
            self.conn
                .execute("DELETE FROM files WHERE id=?1", params![id])?;
        }
        Ok(())
    }

    pub fn status_counts(&self, project_id: i64) -> Result<Vec<(String, i64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT status, count(*) FROM files WHERE project_id=?1 GROUP BY status",
        )?;
        let rows = stmt.query_map(params![project_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<SqlResult<_>>()?)
    }

    pub fn chunk_count(&self, project_id: i64) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT count(*) FROM chunks c JOIN files f ON f.id=c.file_id WHERE f.project_id=?1",
            params![project_id],
            |row| row.get(0),
        )?)
    }

    pub fn create_chat(&self, project_id: i64, title: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO chats(project_id, title) VALUES(?1, ?2)",
            params![project_id, title],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn chats(&self, project_id: i64) -> Result<Vec<ChatRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, title, updated_at FROM chats
             WHERE project_id=?1 ORDER BY updated_at DESC, id DESC",
        )?;
        let rows = stmt.query_map(params![project_id], |row| {
            Ok(ChatRow {
                id: row.get(0)?,
                project_id: row.get(1)?,
                title: row.get(2)?,
                updated_at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<SqlResult<_>>()?)
    }

    pub fn project_path(&self, project_id: i64) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT path FROM projects WHERE id=?1",
                params![project_id],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn chat(&self, chat_id: i64) -> Result<Option<ChatRow>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, project_id, title, updated_at FROM chats WHERE id=?1",
                params![chat_id],
                |row| {
                    Ok(ChatRow {
                        id: row.get(0)?,
                        project_id: row.get(1)?,
                        title: row.get(2)?,
                        updated_at: row.get(3)?,
                    })
                },
            )
            .optional()?)
    }

    /// Previous user turns, most recent last. Used as retrieval history so
    /// "e il secondo?" still finds the first answer's sources.
    pub fn recent_user_texts(&self, chat_id: i64, limit: usize) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT text FROM messages WHERE chat_id=?1 AND role='user'
             ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![chat_id, limit as i64], |row| row.get(0))?;
        let mut texts: Vec<String> = rows.collect::<SqlResult<_>>()?;
        texts.reverse();
        Ok(texts)
    }

    pub fn rename_chat(&self, chat_id: i64, title: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE chats SET title=?2, updated_at=unixepoch() WHERE id=?1",
            params![chat_id, title],
        )?;
        Ok(())
    }

    pub fn delete_chat(&self, chat_id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM chats WHERE id=?1", params![chat_id])?;
        Ok(())
    }

    pub fn touch_chat(&self, chat_id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE chats SET updated_at=unixepoch() WHERE id=?1",
            params![chat_id],
        )?;
        Ok(())
    }

    pub fn append_message(&self, chat_id: i64, message: &NewMessage<'_>) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO messages(chat_id, role, text, citations_json, citations_validated,
                                  incomplete, reasoning, tokens_in, tokens_out)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                chat_id,
                message.role,
                message.text,
                serde_json::to_string(message.citations).unwrap_or_else(|_| "[]".into()),
                message.citations_validated as i64,
                message.incomplete as i64,
                message.reasoning,
                message.tokens_in,
                message.tokens_out,
            ],
        )?;
        self.touch_chat(chat_id)?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Streaming writes the assistant row once, at the end. A cancelled or
    /// failed stream is stored with `incomplete=1` instead of disappearing.
    pub fn finish_message(&self, message_id: i64, message: &NewMessage<'_>) -> Result<()> {
        self.conn.execute(
            "UPDATE messages SET text=?2, citations_json=?3, citations_validated=?4,
                    incomplete=?5, reasoning=?6, tokens_in=?7, tokens_out=?8
             WHERE id=?1",
            params![
                message_id,
                message.text,
                serde_json::to_string(message.citations).unwrap_or_else(|_| "[]".into()),
                message.citations_validated as i64,
                message.incomplete as i64,
                message.reasoning,
                message.tokens_in,
                message.tokens_out,
            ],
        )?;
        Ok(())
    }

    pub fn messages(&self, chat_id: i64) -> Result<Vec<MessageRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, role, text, citations_json, citations_validated, incomplete,
                    reasoning, tokens_in, tokens_out
             FROM messages WHERE chat_id=?1 ORDER BY id",
        )?;
        let rows = stmt.query_map(params![chat_id], |row| {
            let json: String = row.get(3)?;
            Ok(MessageRow {
                id: row.get(0)?,
                role: row.get(1)?,
                text: row.get(2)?,
                citations: serde_json::from_str(&json).unwrap_or_default(),
                citations_validated: row.get::<_, i64>(4)? != 0,
                incomplete: row.get::<_, i64>(5)? != 0,
                reasoning: row.get(6)?,
                tokens_in: row.get::<_, Option<i64>>(7)?.map(|n| n as u64),
                tokens_out: row.get::<_, Option<i64>>(8)?.map(|n| n as u64),
            })
        })?;
        Ok(rows.collect::<SqlResult<_>>()?)
    }

    /// Last user turn and its id, used by regenerate.
    pub fn last_user_message(&self, chat_id: i64) -> Result<Option<(i64, String)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, text FROM messages WHERE chat_id=?1 AND role='user'
                 ORDER BY id DESC LIMIT 1",
                params![chat_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }

    pub fn delete_messages_after(&self, chat_id: i64, message_id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM messages WHERE chat_id=?1 AND id>?2",
            params![chat_id, message_id],
        )?;
        Ok(())
    }

    /// Line range of a chunk, for the ±40 line citation window.
    pub fn chunk_lines(&self, chunk_id: i64) -> Result<Option<(usize, usize)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT start_line, end_line FROM chunks WHERE id=?1",
                params![chunk_id],
                |row| {
                    let start: Option<i64> = row.get(0)?;
                    let end: Option<i64> = row.get(1)?;
                    Ok(start.zip(end).map(|(s, e)| (s as usize, e as usize)))
                },
            )
            .optional()?
            .flatten())
    }

    pub fn neighbours(&self, file_id: i64, ordinal: usize, span: usize) -> Result<Vec<crate::model::ChunkRow>> {
        let low = ordinal.saturating_sub(span) as i64;
        let high = (ordinal + span) as i64;
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.file_id, f.rel_path, c.ordinal, c.text,
                    c.page_start, c.page_end, c.locator_kind, c.locator_start, c.locator_end,
                    c.start_line, c.end_line
             FROM chunks c JOIN files f ON f.id=c.file_id
             WHERE c.file_id=?1 AND c.ordinal BETWEEN ?2 AND ?3
             ORDER BY c.ordinal",
        )?;
        let rows = stmt.query_map(params![file_id, low, high], |row| {
            let page_start: Option<i64> = row.get(5)?;
            let page_end: Option<i64> = row.get(6)?;
            let loc_start: Option<i64> = row.get(8)?;
            let loc_end: Option<i64> = row.get(9)?;
            let line_start: Option<i64> = row.get(10)?;
            let line_end: Option<i64> = row.get(11)?;
            let kind = LocatorKind::parse(&row.get::<_, String>(7)?);
            let locator = kind.label(
                page_start.map(|n| n as usize),
                page_end.map(|n| n as usize),
                line_start.map(|n| n as usize),
                line_end.map(|n| n as usize),
                loc_start.map(|n| n as usize),
                loc_end.map(|n| n as usize),
            );
            Ok(crate::model::ChunkRow {
                id: row.get(0)?,
                file_id: row.get(1)?,
                rel_path: row.get(2)?,
                ordinal: row.get(3)?,
                text: row.get(4)?,
                page_start: page_start.map(|n| n as usize),
                page_end: page_end.map(|n| n as usize),
                locator,
            })
        })?;
        Ok(rows.collect::<SqlResult<_>>()?)
    }

    pub fn projects(&self) -> Result<Vec<ProjectRow>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, path, name FROM projects ORDER BY added_at DESC")?;
        let rows = stmt.query_map([], |row| {
            Ok(ProjectRow {
                id: row.get(0)?,
                path: row.get(1)?,
                name: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<SqlResult<_>>()?)
    }

    pub fn files(&self, project_id: i64) -> Result<Vec<FileView>> {
        let mut stmt = self.conn.prepare(
            "SELECT f.rel_path, f.status, f.kind, f.error, \
             (SELECT count(*) FROM chunks c WHERE c.file_id=f.id) \
             FROM files f WHERE f.project_id=?1 ORDER BY f.rel_path",
        )?;
        let rows = stmt.query_map(params![project_id], |row| {
            Ok(FileView {
                rel_path: row.get(0)?,
                status: row.get(1)?,
                kind: row.get(2)?,
                error: row.get(3)?,
                chunks: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<SqlResult<_>>()?)
    }
}

/// Sequential migrations keyed by `PRAGMA user_version`. The base schema is
/// idempotent (`CREATE IF NOT EXISTS`), so v1 is whatever the base created.
fn migrate(conn: &Connection) -> Result<()> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version < 2 {
        conn.execute_batch(CHAT_SCHEMA)?;
        conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fts_triggers_keep_index_in_sync() {
        let db = Db::in_memory().unwrap();
        let p = db.ensure_project(Path::new("/tmp")).unwrap();
        let f = db
            .upsert_file(p, "a.md", "h", 1, 1, "markdown", "v1", "indexed", None)
            .unwrap();
        let chunk = Chunk {
            text: "fatturazione elettronica".into(),
            tokens: 3,
            start_line: Some(1),
            end_line: Some(1),
            page_start: None,
            page_end: None,
            locator_kind: LocatorKind::Lines,
            locator_start: None,
            locator_end: None,
        };
        db.replace_content(f, &[chunk.clone()], &[vec![1.0, 0.0]], "fake", 2)
            .unwrap();
        assert_eq!(db.fts_search("fattur*", 10).unwrap().len(), 1);
        db.clear_content(f).unwrap();
        assert!(db.fts_search("fattur*", 10).unwrap().is_empty());
    }

    #[test]
    fn line_locator_uses_start_and_end() {
        let db = Db::in_memory().unwrap();
        let p = db.ensure_project(Path::new("/tmp")).unwrap();
        let f = db
            .upsert_file(p, "a.md", "h", 1, 1, "markdown", "v1", "indexed", None)
            .unwrap();
        let chunk = Chunk {
            text: "riga due fino a cinque".into(),
            tokens: 4,
            start_line: Some(2),
            end_line: Some(5),
            page_start: None,
            page_end: None,
            locator_kind: LocatorKind::Lines,
            locator_start: Some(2),
            locator_end: None,
        };
        db.replace_content(f, &[chunk], &[vec![1.0, 0.0]], "fake", 2)
            .unwrap();
        let ids = db.chunk_ids_for_files(&[f]).unwrap();
        let rows = db.fetch_chunks(&ids).unwrap();
        assert_eq!(rows[0].locator, "L2–5");
        let neighbours = db.neighbours(f, 0, 1).unwrap();
        assert_eq!(neighbours[0].locator, "L2–5");
    }

    #[test]
    fn migration_keeps_rows_and_is_idempotent() {
        let dir = std::env::temp_dir().join("cairn-migrate-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cairn.db");
        let _ = std::fs::remove_file(&path);
        {
            let db = Db::open(&path).unwrap();
            let project = db.ensure_project(&dir).unwrap();
            let chat = db.create_chat(project, "prima domanda").unwrap();
            db.append_message(
                chat,
                &NewMessage {
                    role: "user",
                    text: "ciao",
                    citations: &[],
                    citations_validated: false,
                    incomplete: false,
                    reasoning: "",
                    tokens_in: None,
                    tokens_out: None,
                },
            )
            .unwrap();
        }
        // Simulate a database written before the chat migration.
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch("DROP TABLE messages; DROP TABLE chats; PRAGMA user_version=0;")
                .unwrap();
        }
        let db = Db::open(&path).unwrap();
        let version: i64 = db
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        // The old chat rows are gone because the tables were dropped, but the
        // project survived and the new schema is usable.
        let project = db.projects().unwrap()[0].id;
        let chat = db.create_chat(project, "dopo").unwrap();
        db.rename_chat(chat, "rinominata").unwrap();
        assert_eq!(db.chats(project).unwrap()[0].title, "rinominata");
        assert!(db.messages(chat).unwrap().is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn chat_messages_roundtrip_with_citations() {
        let db = Db::in_memory().unwrap();
        let project = db.ensure_project(&std::env::temp_dir()).unwrap();
        let chat = db.create_chat(project, "t").unwrap();
        assert_eq!(db.chat(chat).unwrap().unwrap().title, "t");
        let citation = crate::model::Citation {
            number: 1,
            chunk_id: 7,
            rel_path: "a.md".into(),
            locator: "L3".into(),
            preview: "testo".into(),
        };
        let id = db
            .append_message(
                chat,
                &NewMessage {
                    role: "assistant",
                    text: "risposta [1]",
                    citations: &[citation],
                    citations_validated: true,
                    incomplete: true,
                    reasoning: "pensiero",
                    tokens_in: Some(300),
                    tokens_out: Some(12),
                },
            )
            .unwrap();
        let rows = db.messages(chat).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].citations[0].chunk_id, 7);
        assert!(rows[0].citations_validated);
        assert!(rows[0].incomplete);
        assert_eq!(rows[0].tokens_in, Some(300));
        db.finish_message(
            id,
            &NewMessage {
                role: "assistant",
                text: "finito",
                citations: &[],
                citations_validated: false,
                incomplete: false,
                reasoning: "",
                tokens_in: None,
                tokens_out: Some(20),
            },
        )
        .unwrap();
        assert_eq!(db.messages(chat).unwrap()[0].text, "finito");
        assert_eq!(db.last_user_message(chat).unwrap(), None);
        // Retrieval history keeps the last user turns in chronological order.
        for text in ["prima", "seconda"] {
            db.append_message(
                chat,
                &NewMessage {
                    role: "user",
                    text,
                    citations: &[],
                    citations_validated: false,
                    incomplete: false,
                    reasoning: "",
                    tokens_in: None,
                    tokens_out: None,
                },
            )
            .unwrap();
        }
        assert_eq!(db.recent_user_texts(chat, 1).unwrap(), vec!["seconda"]);
        assert_eq!(db.recent_user_texts(chat, 5).unwrap(), vec!["prima", "seconda"]);
        assert_eq!(db.last_user_message(chat).unwrap().unwrap().1, "seconda");
        db.delete_chat(chat).unwrap();
        assert!(db.chats(project).unwrap().is_empty());
    }
}

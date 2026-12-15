use chrono::{DateTime, Utc};
use rand::Rng;
use rusqlite::{Connection, ErrorCode, OptionalExtension, params, params_from_iter};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

use crate::auth::{SESSION_TTL_SECS, hash_session_token};
use crate::bible::{BibleCatalog, VerseEntry};
use crate::error::AppError;
use crate::models::{
    AdminRecordingItem, AdminRecordingSort, AdminReportDetail, AdminReportItem, ChapterRef,
    CreateRecordingResponse, FeedRecordingItem, FeedSort, Gender, Paginated, PatchField,
    ProfilePatch, ProfileRecordingItem, ProfileStatsResponse, PublicUserProfile,
    RandomRecordingResponse, RecordingStatus, Role, StreamRangeMode, StreamRecordingPayload,
    StreamTimingConfig, StreamTimingMode, UserRecord, VoteKind, VoteResponse, audio_url,
};

#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

#[derive(Debug, Clone)]
pub struct RecordingMeta {
    pub id: String,
    pub user_id: String,
    pub status: RecordingStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersistedStreamRange {
    Full,
    Range { start: ChapterRef, end: ChapterRef },
}

#[derive(Debug, Clone, Default)]
pub struct AdminRecordingFilter {
    pub status: Option<RecordingStatus>,
    pub min_likes: Option<u64>,
    pub min_dislikes: Option<u64>,
    pub min_reports: Option<u64>,
    pub sort: Option<AdminRecordingSort>,
    pub limit: u64,
    pub offset: u64,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| AppError::Internal(format!("create db dir: {e}")))?;
        }
        let conn =
            Connection::open(path).map_err(|e| AppError::Internal(format!("open db: {e}")))?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, AppError> {
        let conn = Connection::open_in_memory()
            .map_err(|e| AppError::Internal(format!("open memory db: {e}")))?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA busy_timeout = 5000;

             CREATE TABLE IF NOT EXISTS users (
                 id TEXT PRIMARY KEY,
                 username TEXT NOT NULL UNIQUE,
                 password_hash TEXT NOT NULL,
                 role TEXT NOT NULL DEFAULT 'user' CHECK (role IN ('user', 'admin')),
                 name TEXT,
                 gender TEXT CHECK (gender IS NULL OR gender IN ('male', 'female')),
                 country TEXT,
                 created_at TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS sessions (
                 token TEXT PRIMARY KEY,
                 user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                 created_at TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_sessions_user ON sessions(user_id);

             CREATE TABLE IF NOT EXISTS recordings (
                 id TEXT PRIMARY KEY,
                 user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                 book TEXT NOT NULL,
                 chapter INTEGER NOT NULL,
                 verse INTEGER NOT NULL,
                 duration_ms INTEGER NOT NULL,
                 status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'accepted', 'rejected')),
                 rejection_reason TEXT,
                 created_at TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_recordings_verse_status
                 ON recordings(book, chapter, verse, status);
             CREATE INDEX IF NOT EXISTS idx_recordings_user_status
                 ON recordings(user_id, status);
             CREATE INDEX IF NOT EXISTS idx_recordings_status_created
                 ON recordings(status, created_at DESC);

             CREATE TABLE IF NOT EXISTS votes (
                 recording_id TEXT NOT NULL REFERENCES recordings(id) ON DELETE CASCADE,
                 user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                 vote TEXT NOT NULL CHECK (vote IN ('like', 'dislike')),
                 PRIMARY KEY (recording_id, user_id)
             );
             CREATE INDEX IF NOT EXISTS idx_votes_recording_vote ON votes(recording_id, vote);

             CREATE TABLE IF NOT EXISTS reports (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 recording_id TEXT NOT NULL REFERENCES recordings(id) ON DELETE CASCADE,
                 user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                 reason TEXT,
                 dismissed INTEGER NOT NULL DEFAULT 0,
                 created_at TEXT NOT NULL
             );
             CREATE UNIQUE INDEX IF NOT EXISTS idx_reports_active_unique
                 ON reports(recording_id, user_id) WHERE dismissed = 0;
             CREATE INDEX IF NOT EXISTS idx_reports_recording_active
                 ON reports(recording_id, dismissed);
             CREATE INDEX IF NOT EXISTS idx_reports_dismissed_recording
                 ON reports(dismissed, recording_id);

             CREATE TABLE IF NOT EXISTS listens (
                 user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                 book TEXT NOT NULL,
                 chapter INTEGER NOT NULL,
                 verse INTEGER NOT NULL,
                 listen_count INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (user_id, book, chapter, verse)
             );

             CREATE TABLE IF NOT EXISTS verse_listens (
                 book TEXT NOT NULL,
                 chapter INTEGER NOT NULL,
                 verse INTEGER NOT NULL,
                 listen_count INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (book, chapter, verse)
             );

             CREATE TABLE IF NOT EXISTS stream_config (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 mode TEXT NOT NULL CHECK (mode IN ('full', 'range')),
                 start_book TEXT,
                 start_chapter INTEGER,
                 end_book TEXT,
                 end_chapter INTEGER,
                 updated_at TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS stream_timing_config (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 mode TEXT NOT NULL CHECK (mode IN ('wpm', 'fixed_seconds')),
                 fixed_seconds INTEGER NOT NULL CHECK (fixed_seconds >= 1),
                 wpm INTEGER NOT NULL CHECK (wpm >= 1),
                 updated_at TEXT NOT NULL
             );",
        )
        .map_err(|e| AppError::Internal(format!("schema init: {e}")))?;
        Ok(())
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, AppError> {
        self.conn
            .lock()
            .map_err(|_| AppError::Internal("db lock poisoned".into()))
    }

    pub fn create_user(
        &self,
        username: &str,
        password_hash: &str,
        role: Role,
    ) -> Result<UserRecord, AppError> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        let res = conn.execute(
            "INSERT INTO users (id, username, password_hash, role, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, username, password_hash, role.as_str(), now],
        );
        match res {
            Ok(_) => Ok(UserRecord {
                id,
                username: username.to_string(),
                password_hash: password_hash.to_string(),
                role,
                name: None,
                gender: None,
                country: None,
            }),
            Err(rusqlite::Error::SqliteFailure(err, _))
                if err.code == ErrorCode::ConstraintViolation =>
            {
                Err(AppError::Conflict("username already exists".into()))
            }
            Err(e) => Err(AppError::Internal(format!("create user: {e}"))),
        }
    }

    pub fn find_user_by_username(&self, username: &str) -> Result<Option<UserRecord>, AppError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT id, username, password_hash, role, name, gender, country
             FROM users WHERE username = ?1",
            params![username],
            row_to_user,
        )
        .optional()
        .map_err(|e| AppError::Internal(format!("find user by username: {e}")))
    }

    pub fn find_user_by_id(&self, user_id: &str) -> Result<Option<UserRecord>, AppError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT id, username, password_hash, role, name, gender, country
             FROM users WHERE id = ?1",
            params![user_id],
            row_to_user,
        )
        .optional()
        .map_err(|e| AppError::Internal(format!("find user by id: {e}")))
    }

    pub fn set_user_role(&self, user_id: &str, role: Role) -> Result<bool, AppError> {
        let conn = self.lock()?;
        let n = conn
            .execute(
                "UPDATE users SET role = ?1 WHERE id = ?2",
                params![role.as_str(), user_id],
            )
            .map_err(|e| AppError::Internal(format!("set user role: {e}")))?;
        Ok(n > 0)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_user_with_session(
        &self,
        username: &str,
        password_hash: &str,
        role: Role,
        name: &str,
        gender: Gender,
        country: &str,
        token: &str,
    ) -> Result<UserRecord, AppError> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let token_hash = hash_session_token(token);
        let mut conn = self.lock()?;
        let tx = conn
            .transaction()
            .map_err(|e| AppError::Internal(format!("begin register tx: {e}")))?;
        let res = tx.execute(
            "INSERT INTO users (id, username, password_hash, role, name, gender, country, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                username,
                password_hash,
                role.as_str(),
                name,
                gender.as_str(),
                country,
                now
            ],
        );
        match res {
            Ok(_) => {}
            Err(rusqlite::Error::SqliteFailure(err, _))
                if err.code == ErrorCode::ConstraintViolation =>
            {
                return Err(AppError::Conflict("username already exists".into()));
            }
            Err(e) => return Err(AppError::Internal(format!("create user: {e}"))),
        }
        tx.execute(
            "INSERT INTO sessions (token, user_id, created_at) VALUES (?1, ?2, ?3)",
            params![token_hash, id, now],
        )
        .map_err(|e| AppError::Internal(format!("create session: {e}")))?;
        tx.commit()
            .map_err(|e| AppError::Internal(format!("commit register tx: {e}")))?;
        Ok(UserRecord {
            id,
            username: username.to_string(),
            password_hash: password_hash.to_string(),
            role,
            name: Some(name.to_string()),
            gender: Some(gender),
            country: Some(country.to_string()),
        })
    }

    pub fn create_session(&self, token: &str, user_id: &str) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        let token_hash = hash_session_token(token);
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO sessions (token, user_id, created_at) VALUES (?1, ?2, ?3)",
            params![token_hash, user_id, now],
        )
        .map_err(|e| AppError::Internal(format!("create session: {e}")))?;
        Ok(())
    }

    pub fn find_user_by_session(&self, token: &str) -> Result<Option<UserRecord>, AppError> {
        let token_hash = hash_session_token(token);
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT u.id, u.username, u.password_hash, u.role, u.name, u.gender, u.country, s.created_at
                 FROM sessions s
                 JOIN users u ON u.id = s.user_id
                 WHERE s.token = ?1",
                params![token_hash],
                |r| Ok((row_to_user(r)?, r.get::<_, String>(7)?)),
            )
            .optional()
            .map_err(|e| AppError::Internal(format!("find session: {e}")))?;

        let Some((user, created_at)) = row else {
            return Ok(None);
        };
        let expired = DateTime::parse_from_rfc3339(&created_at)
            .map(|dt| {
                Utc::now()
                    .signed_duration_since(dt.with_timezone(&Utc))
                    .num_seconds()
                    > SESSION_TTL_SECS
            })
            .unwrap_or(true);
        if expired {
            let _ = conn.execute("DELETE FROM sessions WHERE token = ?1", params![token_hash]);
            return Ok(None);
        }
        Ok(Some(user))
    }

    pub fn delete_session(&self, token: &str) -> Result<(), AppError> {
        let token_hash = hash_session_token(token);
        let conn = self.lock()?;
        conn.execute("DELETE FROM sessions WHERE token = ?1", params![token_hash])
            .map_err(|e| AppError::Internal(format!("delete session: {e}")))?;
        Ok(())
    }

    pub fn update_profile(
        &self,
        user_id: &str,
        patch: ProfilePatch,
    ) -> Result<UserRecord, AppError> {
        let conn = self.lock()?;
        let mut user = conn
            .query_row(
                "SELECT id, username, password_hash, role, name, gender, country
                 FROM users WHERE id = ?1",
                params![user_id],
                row_to_user,
            )
            .optional()
            .map_err(|e| AppError::Internal(format!("load user for patch: {e}")))?
            .ok_or_else(|| AppError::NotFound("user not found".into()))?;

        match patch.name {
            PatchField::Missing => {}
            PatchField::Null => user.name = None,
            PatchField::Value(v) => user.name = Some(v),
        }
        match patch.gender {
            PatchField::Missing => {}
            PatchField::Null => user.gender = None,
            PatchField::Value(v) => user.gender = Some(v),
        }
        match patch.country {
            PatchField::Missing => {}
            PatchField::Null => user.country = None,
            PatchField::Value(v) => user.country = Some(v),
        }

        conn.execute(
            "UPDATE users SET name = ?1, gender = ?2, country = ?3 WHERE id = ?4",
            params![
                user.name,
                user.gender.map(Gender::as_str),
                user.country,
                user.id
            ],
        )
        .map_err(|e| AppError::Internal(format!("update profile: {e}")))?;

        Ok(user)
    }

    pub fn create_recording(
        &self,
        id: &str,
        user_id: &str,
        book: &str,
        chapter: u32,
        verse: u32,
        duration_ms: u64,
    ) -> Result<CreateRecordingResponse, AppError> {
        let created_at = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO recordings (id, user_id, book, chapter, verse, duration_ms, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'pending', ?7)",
            params![
                id,
                user_id,
                book,
                chapter,
                verse,
                clamp_i64(duration_ms),
                created_at
            ],
        )
        .map_err(|e| AppError::Internal(format!("create recording: {e}")))?;

        Ok(CreateRecordingResponse {
            id: id.to_string(),
            user_id: user_id.to_string(),
            book: book.to_string(),
            chapter,
            verse,
            duration_ms,
            status: RecordingStatus::Pending,
            created_at,
        })
    }

    pub fn get_recording_meta(
        &self,
        recording_id: &str,
    ) -> Result<Option<RecordingMeta>, AppError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT id, user_id, status FROM recordings WHERE id = ?1",
            params![recording_id],
            |row| {
                let status_str: String = row.get(2)?;
                Ok(RecordingMeta {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    status: parse_db_status(2, &status_str)?,
                })
            },
        )
        .optional()
        .map_err(|e| AppError::Internal(format!("get recording meta: {e}")))
    }

    pub fn delete_recording(&self, recording_id: &str) -> Result<bool, AppError> {
        let conn = self.lock()?;
        let n = conn
            .execute(
                "DELETE FROM recordings WHERE id = ?1",
                params![recording_id],
            )
            .map_err(|e| AppError::Internal(format!("delete recording: {e}")))?;
        Ok(n > 0)
    }

    pub fn count_accepted_recordings_for_verse(
        &self,
        book: &str,
        chapter: u32,
        verse: u32,
    ) -> Result<u64, AppError> {
        let conn = self.lock()?;
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM recordings
                 WHERE book = ?1 AND chapter = ?2 AND verse = ?3 AND status = 'accepted'",
                params![book, chapter, verse],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Internal(format!("count verse recordings: {e}")))?;
        Ok(count as u64)
    }

    pub fn count_accepted_recordings_for_chapter(
        &self,
        book: &str,
        chapter: u32,
    ) -> Result<HashMap<u32, u64>, AppError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT verse, COUNT(*) FROM recordings
                 WHERE book = ?1 AND chapter = ?2 AND status = 'accepted'
                 GROUP BY verse",
            )
            .map_err(|e| AppError::Internal(format!("prepare chapter counts: {e}")))?;
        let rows = stmt
            .query_map(params![book, chapter], |r| {
                Ok((r.get::<_, u32>(0)?, r.get::<_, i64>(1)? as u64))
            })
            .map_err(|e| AppError::Internal(format!("query chapter counts: {e}")))?;
        let mut map = HashMap::new();
        for row in rows {
            let (v, c) = row.map_err(|e| AppError::Internal(format!("row chapter counts: {e}")))?;
            map.insert(v, c);
        }
        Ok(map)
    }

    pub fn random_unrecorded_verse<'a>(
        &self,
        bible: &'a BibleCatalog,
    ) -> Result<Option<&'a VerseEntry>, AppError> {
        let total = bible.total_verses();
        if total == 0 {
            return Ok(None);
        }
        let recorded = self.recorded_verse_indices(bible)?;
        if recorded.len() >= total {
            return Ok(None);
        }
        let mut rng = rand::rng();
        if recorded.len() * 2 < total {
            for _ in 0..64 {
                let idx = rng.random_range(0..total);
                if !recorded.contains(&idx) {
                    return Ok(bible.at_index(idx));
                }
            }
        }
        let unrecorded: Vec<usize> = (0..total).filter(|idx| !recorded.contains(idx)).collect();
        if unrecorded.is_empty() {
            return Ok(None);
        }
        let pick = rng.random_range(0..unrecorded.len());
        Ok(bible.at_index(unrecorded[pick]))
    }

    fn recorded_verse_indices(&self, bible: &BibleCatalog) -> Result<HashSet<usize>, AppError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT DISTINCT book, chapter, verse FROM recordings WHERE status = 'accepted'",
            )
            .map_err(|e| AppError::Internal(format!("prepare recorded verses: {e}")))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, u32>(1)?,
                    r.get::<_, u32>(2)?,
                ))
            })
            .map_err(|e| AppError::Internal(format!("query recorded verses: {e}")))?;
        let mut set = HashSet::new();
        for row in rows {
            let (book, chapter, verse) =
                row.map_err(|e| AppError::Internal(format!("row recorded verses: {e}")))?;
            if let Some(idx) = bible.index_of(&book, chapter, verse) {
                set.insert(idx);
            }
        }
        Ok(set)
    }

    pub fn random_accepted_recording(
        &self,
        book: &str,
        chapter: u32,
        verse: u32,
        viewer_user_id: Option<&str>,
    ) -> Result<Option<RandomRecordingResponse>, AppError> {
        let conn = self.lock()?;
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM recordings
                 WHERE book = ?1 AND chapter = ?2 AND verse = ?3 AND status = 'accepted'",
                params![book, chapter, verse],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Internal(format!("count random recording: {e}")))?;
        if count <= 0 {
            return Ok(None);
        }
        let offset = rand::rng().random_range(0..count as usize) as i64;
        conn.query_row(
            "SELECT
                 r.id, r.book, r.chapter, r.verse, r.duration_ms,
                 COALESCE((SELECT COUNT(*) FROM votes v WHERE v.recording_id = r.id AND v.vote = 'like'), 0) AS likes,
                 COALESCE((SELECT COUNT(*) FROM votes v WHERE v.recording_id = r.id AND v.vote = 'dislike'), 0) AS dislikes,
                 (SELECT v.vote FROM votes v WHERE v.recording_id = r.id AND v.user_id = ?4) AS user_vote,
                 u.id, u.name, u.gender, u.country
             FROM recordings r
             JOIN users u ON u.id = r.user_id
             WHERE r.book = ?1 AND r.chapter = ?2 AND r.verse = ?3 AND r.status = 'accepted'
             LIMIT 1 OFFSET ?5",
            params![book, chapter, verse, viewer_user_id, offset],
            |row| {
                let id: String = row.get(0)?;
                let user_vote: Option<String> = row.get(7)?;
                let gender: Option<String> = row.get(10)?;
                Ok(RandomRecordingResponse {
                    audio_url: audio_url(&id),
                    id,
                    book: row.get(1)?,
                    chapter: row.get(2)?,
                    verse: row.get(3)?,
                    duration_ms: row.get::<_, i64>(4)? as u64,
                    likes: row.get::<_, i64>(5)? as u64,
                    dislikes: row.get::<_, i64>(6)? as u64,
                    user_vote: user_vote.as_deref().and_then(VoteKind::parse),
                    reader: PublicUserProfile {
                        id: row.get(8)?,
                        name: row.get(9)?,
                        gender: gender.as_deref().and_then(|g| Gender::parse(g).ok()),
                        country: row.get(11)?,
                    },
                })
            },
        )
        .optional()
        .map_err(|e| AppError::Internal(format!("query random recording: {e}")))
    }

    pub fn random_accepted_stream_recording(
        &self,
        book: &str,
        chapter: u32,
        verse: u32,
    ) -> Result<Option<StreamRecordingPayload>, AppError> {
        let rec = self.random_accepted_recording(book, chapter, verse, None)?;
        Ok(rec.map(|r| StreamRecordingPayload {
            id: r.id,
            audio_url: r.audio_url,
            duration_ms: r.duration_ms,
            likes: r.likes,
            dislikes: r.dislikes,
            reader: r.reader,
        }))
    }

    pub fn list_profile_recordings(
        &self,
        user_id: &str,
        status: Option<RecordingStatus>,
        limit: u64,
        offset: u64,
        bible: &BibleCatalog,
    ) -> Result<Paginated<ProfileRecordingItem>, AppError> {
        let conn = self.lock()?;
        let status_str = status.map(RecordingStatus::as_str);

        let total: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM recordings
                 WHERE user_id = ?1 AND (?2 IS NULL OR status = ?2)",
                params![user_id, status_str],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Internal(format!("count profile recordings: {e}")))?;

        let mut stmt = conn
            .prepare(
                "SELECT
                     r.id, r.book, r.chapter, r.verse, r.duration_ms, r.status, r.rejection_reason,
                     COALESCE((SELECT COUNT(*) FROM votes v WHERE v.recording_id = r.id AND v.vote = 'like'), 0) AS likes,
                     COALESCE((SELECT COUNT(*) FROM votes v WHERE v.recording_id = r.id AND v.vote = 'dislike'), 0) AS dislikes,
                     r.created_at
                 FROM recordings r
                 WHERE r.user_id = ?1 AND (?2 IS NULL OR r.status = ?2)
                 ORDER BY r.created_at DESC, r.rowid DESC
                 LIMIT ?3 OFFSET ?4",
            )
            .map_err(|e| AppError::Internal(format!("prepare profile recordings: {e}")))?;

        let rows = stmt
            .query_map(
                params![user_id, status_str, clamp_i64(limit), clamp_i64(offset)],
                |row| {
                    let id: String = row.get(0)?;
                    let book: String = row.get(1)?;
                    let chapter: u32 = row.get(2)?;
                    let verse: u32 = row.get(3)?;
                    let st: String = row.get(5)?;
                    let text = bible
                        .get_verse(&book, chapter, verse)
                        .map(|v| v.text.clone())
                        .unwrap_or_default();
                    Ok(ProfileRecordingItem {
                        audio_url: audio_url(&id),
                        id,
                        book,
                        chapter,
                        verse,
                        text,
                        duration_ms: row.get::<_, i64>(4)? as u64,
                        status: parse_db_status(5, &st)?,
                        rejection_reason: row.get(6)?,
                        likes: row.get::<_, i64>(7)? as u64,
                        dislikes: row.get::<_, i64>(8)? as u64,
                        created_at: row.get(9)?,
                    })
                },
            )
            .map_err(|e| AppError::Internal(format!("query profile recordings: {e}")))?;

        let mut items = Vec::new();
        for row in rows {
            items
                .push(row.map_err(|e| AppError::Internal(format!("row profile recordings: {e}")))?);
        }
        Ok(Paginated {
            items,
            total: total as u64,
        })
    }

    pub fn list_feed_recordings(
        &self,
        sort: FeedSort,
        limit: u64,
        offset: u64,
        viewer_user_id: Option<&str>,
        bible: &BibleCatalog,
    ) -> Result<Paginated<FeedRecordingItem>, AppError> {
        let conn = self.lock()?;
        let total: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM recordings WHERE status != 'rejected'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Internal(format!("count feed: {e}")))?;

        let order_clause = match sort {
            FeedSort::Newest => "r.created_at DESC, r.rowid DESC",
            FeedSort::Popular => "likes DESC, r.created_at DESC, r.rowid DESC",
            FeedSort::Random => "RANDOM()",
        };
        let sql = format!(
            "SELECT
                 r.id, r.book, r.chapter, r.verse, r.duration_ms,
                 COALESCE((SELECT COUNT(*) FROM votes v WHERE v.recording_id = r.id AND v.vote = 'like'), 0) AS likes,
                 COALESCE((SELECT COUNT(*) FROM votes v WHERE v.recording_id = r.id AND v.vote = 'dislike'), 0) AS dislikes,
                 COALESCE((SELECT COUNT(*) FROM reports rp WHERE rp.recording_id = r.id AND rp.dismissed = 0), 0) AS reports,
                 (SELECT v.vote FROM votes v WHERE v.recording_id = r.id AND v.user_id = ?1) AS user_vote,
                 u.id, u.name, u.gender, u.country,
                 r.created_at
             FROM recordings r
             JOIN users u ON u.id = r.user_id
             WHERE r.status != 'rejected'
             ORDER BY {order_clause}
             LIMIT ?2 OFFSET ?3"
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| AppError::Internal(format!("prepare feed: {e}")))?;
        let rows = stmt
            .query_map(
                params![viewer_user_id, clamp_i64(limit), clamp_i64(offset)],
                |row| {
                    let id: String = row.get(0)?;
                    let book: String = row.get(1)?;
                    let chapter: u32 = row.get(2)?;
                    let verse: u32 = row.get(3)?;
                    let user_vote: Option<String> = row.get(8)?;
                    let gender: Option<String> = row.get(11)?;
                    let text = bible
                        .get_verse(&book, chapter, verse)
                        .map(|v| v.text.clone())
                        .unwrap_or_default();
                    Ok(FeedRecordingItem {
                        audio_url: audio_url(&id),
                        id,
                        book,
                        chapter,
                        verse,
                        text,
                        duration_ms: row.get::<_, i64>(4)? as u64,
                        likes: row.get::<_, i64>(5)? as u64,
                        dislikes: row.get::<_, i64>(6)? as u64,
                        reports: row.get::<_, i64>(7)? as u64,
                        user_vote: user_vote.as_deref().and_then(VoteKind::parse),
                        reader: PublicUserProfile {
                            id: row.get(9)?,
                            name: row.get(10)?,
                            gender: gender.as_deref().and_then(|g| Gender::parse(g).ok()),
                            country: row.get(12)?,
                        },
                        created_at: row.get(13)?,
                    })
                },
            )
            .map_err(|e| AppError::Internal(format!("query feed: {e}")))?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|e| AppError::Internal(format!("row feed: {e}")))?);
        }
        Ok(Paginated {
            items,
            total: total as u64,
        })
    }

    pub fn set_vote(
        &self,
        recording_id: &str,
        user_id: &str,
        vote: VoteKind,
    ) -> Result<VoteResponse, AppError> {
        let conn = self.lock()?;
        ensure_feedback_allowed(&conn, recording_id)?;
        conn.execute(
            "INSERT INTO votes (recording_id, user_id, vote) VALUES (?1, ?2, ?3)
             ON CONFLICT(recording_id, user_id) DO UPDATE SET vote = excluded.vote",
            params![recording_id, user_id, vote.as_str()],
        )
        .map_err(|e| AppError::Internal(format!("upsert vote: {e}")))?;

        let (likes, dislikes) = vote_counts(&conn, recording_id)?;
        Ok(VoteResponse {
            id: recording_id.to_string(),
            likes,
            dislikes,
            user_vote: Some(vote),
        })
    }

    pub fn delete_vote(&self, recording_id: &str, user_id: &str) -> Result<VoteResponse, AppError> {
        let conn = self.lock()?;
        ensure_feedback_allowed(&conn, recording_id)?;
        conn.execute(
            "DELETE FROM votes WHERE recording_id = ?1 AND user_id = ?2",
            params![recording_id, user_id],
        )
        .map_err(|e| AppError::Internal(format!("delete vote: {e}")))?;

        let (likes, dislikes) = vote_counts(&conn, recording_id)?;
        Ok(VoteResponse {
            id: recording_id.to_string(),
            likes,
            dislikes,
            user_vote: None,
        })
    }

    pub fn report_recording(
        &self,
        recording_id: &str,
        user_id: &str,
        reason: Option<String>,
    ) -> Result<(), AppError> {
        let conn = self.lock()?;
        ensure_feedback_allowed(&conn, recording_id)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO reports (recording_id, user_id, reason, dismissed, created_at)
             VALUES (?1, ?2, ?3, 0, ?4)
             ON CONFLICT(recording_id, user_id) WHERE dismissed = 0 DO NOTHING",
            params![recording_id, user_id, reason, now],
        )
        .map_err(|e| AppError::Internal(format!("insert report: {e}")))?;
        Ok(())
    }

    pub fn admin_list_recordings(
        &self,
        filter: AdminRecordingFilter,
        bible: &BibleCatalog,
    ) -> Result<Paginated<AdminRecordingItem>, AppError> {
        let conn = self.lock()?;
        let status = filter.status.unwrap_or(RecordingStatus::Pending);
        let min_likes = clamp_i64(filter.min_likes.unwrap_or(0));
        let min_dislikes = clamp_i64(filter.min_dislikes.unwrap_or(0));
        let min_reports = clamp_i64(filter.min_reports.unwrap_or(0));
        let sort = filter.sort.unwrap_or(AdminRecordingSort::Newest);

        let base_cte = "WITH enriched AS (
            SELECT
                r.rowid AS rid,
                r.id, r.user_id, r.book, r.chapter, r.verse, r.duration_ms, r.status, r.created_at,
                COALESCE((SELECT COUNT(*) FROM votes v WHERE v.recording_id = r.id AND v.vote = 'like'), 0) AS likes,
                COALESCE((SELECT COUNT(*) FROM votes v WHERE v.recording_id = r.id AND v.vote = 'dislike'), 0) AS dislikes,
                COALESCE((SELECT COUNT(*) FROM reports rp WHERE rp.recording_id = r.id AND rp.dismissed = 0), 0) AS reports
            FROM recordings r
            WHERE r.status = ?1
        )";

        let count_sql = format!(
            "{base_cte}
             SELECT COUNT(*) FROM enriched
             WHERE likes >= ?2 AND dislikes >= ?3 AND reports >= ?4"
        );
        let total: i64 = conn
            .query_row(
                &count_sql,
                params![status.as_str(), min_likes, min_dislikes, min_reports],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Internal(format!("admin count recordings: {e}")))?;

        let order_clause = match sort {
            AdminRecordingSort::Newest => "created_at DESC, rid DESC",
            AdminRecordingSort::Oldest => "created_at ASC, rid ASC",
            AdminRecordingSort::LikesDesc => "likes DESC, created_at DESC, rid DESC",
            AdminRecordingSort::DislikesDesc => "dislikes DESC, created_at DESC, rid DESC",
            AdminRecordingSort::ReportsDesc => "reports DESC, created_at DESC, rid DESC",
        };
        let list_sql = format!(
            "{base_cte}
             SELECT id, user_id, book, chapter, verse, duration_ms, status, likes, dislikes, reports, created_at
             FROM enriched
             WHERE likes >= ?2 AND dislikes >= ?3 AND reports >= ?4
             ORDER BY {order_clause}
             LIMIT ?5 OFFSET ?6"
        );
        let mut stmt = conn
            .prepare(&list_sql)
            .map_err(|e| AppError::Internal(format!("prepare admin recordings: {e}")))?;
        let rows = stmt
            .query_map(
                params![
                    status.as_str(),
                    min_likes,
                    min_dislikes,
                    min_reports,
                    clamp_i64(filter.limit),
                    clamp_i64(filter.offset)
                ],
                |row| {
                    let id: String = row.get(0)?;
                    let book: String = row.get(2)?;
                    let chapter: u32 = row.get(3)?;
                    let verse: u32 = row.get(4)?;
                    let st: String = row.get(6)?;
                    let text = bible
                        .get_verse(&book, chapter, verse)
                        .map(|v| v.text.clone())
                        .unwrap_or_default();
                    Ok(AdminRecordingItem {
                        audio_url: audio_url(&id),
                        id,
                        user_id: row.get(1)?,
                        book,
                        chapter,
                        verse,
                        text,
                        duration_ms: row.get::<_, i64>(5)? as u64,
                        status: parse_db_status(6, &st)?,
                        likes: row.get::<_, i64>(7)? as u64,
                        dislikes: row.get::<_, i64>(8)? as u64,
                        reports: row.get::<_, i64>(9)? as u64,
                        created_at: row.get(10)?,
                    })
                },
            )
            .map_err(|e| AppError::Internal(format!("query admin recordings: {e}")))?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|e| AppError::Internal(format!("row admin recordings: {e}")))?);
        }
        Ok(Paginated {
            items,
            total: total as u64,
        })
    }

    pub fn accept_recording(&self, recording_id: &str) -> Result<bool, AppError> {
        let conn = self.lock()?;
        let n = conn
            .execute(
                "UPDATE recordings SET status = 'accepted', rejection_reason = NULL WHERE id = ?1",
                params![recording_id],
            )
            .map_err(|e| AppError::Internal(format!("accept recording: {e}")))?;
        Ok(n > 0)
    }

    pub fn reject_recording(
        &self,
        recording_id: &str,
        reason: Option<&str>,
    ) -> Result<bool, AppError> {
        let mut conn = self.lock()?;
        let tx = conn
            .transaction()
            .map_err(|e| AppError::Internal(format!("begin reject tx: {e}")))?;
        let n = tx
            .execute(
                "UPDATE recordings SET status = 'rejected', rejection_reason = ?2 WHERE id = ?1",
                params![recording_id, reason],
            )
            .map_err(|e| AppError::Internal(format!("reject recording: {e}")))?;
        if n > 0 {
            tx.execute(
                "UPDATE reports SET dismissed = 1 WHERE recording_id = ?1 AND dismissed = 0",
                params![recording_id],
            )
            .map_err(|e| AppError::Internal(format!("dismiss reports on reject: {e}")))?;
        }
        tx.commit()
            .map_err(|e| AppError::Internal(format!("commit reject tx: {e}")))?;
        Ok(n > 0)
    }

    pub fn admin_list_reports(
        &self,
        limit: u64,
        offset: u64,
        bible: &BibleCatalog,
    ) -> Result<Paginated<AdminReportItem>, AppError> {
        let conn = self.lock()?;
        let total: i64 = conn
            .query_row(
                "SELECT COUNT(DISTINCT rp.recording_id)
                 FROM reports rp
                 JOIN recordings r ON r.id = rp.recording_id
                 WHERE rp.dismissed = 0 AND r.status != 'rejected'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Internal(format!("count admin reports: {e}")))?;

        let mut stmt = conn
            .prepare(
                "SELECT r.id, r.book, r.chapter, r.verse, COUNT(rp.id) AS cnt, MAX(rp.created_at) AS latest
                 FROM recordings r
                 JOIN reports rp ON rp.recording_id = r.id AND rp.dismissed = 0
                 WHERE r.status != 'rejected'
                 GROUP BY r.id
                 ORDER BY cnt DESC, latest DESC, r.rowid DESC
                 LIMIT ?1 OFFSET ?2",
            )
            .map_err(|e| AppError::Internal(format!("prepare admin reports: {e}")))?;

        let recs = stmt
            .query_map(params![clamp_i64(limit), clamp_i64(offset)], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, u32>(2)?,
                    row.get::<_, u32>(3)?,
                ))
            })
            .map_err(|e| AppError::Internal(format!("query admin reports: {e}")))?;

        let mut rec_rows = Vec::new();
        for r in recs {
            rec_rows.push(r.map_err(|e| AppError::Internal(format!("row admin reports: {e}")))?);
        }

        if rec_rows.is_empty() {
            return Ok(Paginated {
                items: Vec::new(),
                total: total as u64,
            });
        }

        let placeholders = (1..=rec_rows.len())
            .map(|i| format!("?{i}"))
            .collect::<Vec<_>>()
            .join(", ");
        let detail_sql = format!(
            "SELECT recording_id, user_id, reason, created_at FROM reports
             WHERE dismissed = 0 AND recording_id IN ({placeholders})
             ORDER BY created_at ASC, id ASC"
        );
        let mut detail_stmt = conn
            .prepare(&detail_sql)
            .map_err(|e| AppError::Internal(format!("prepare report details: {e}")))?;
        let id_params: Vec<&str> = rec_rows.iter().map(|(id, _, _, _)| id.as_str()).collect();
        let detail_rows = detail_stmt
            .query_map(params_from_iter(id_params), |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    AdminReportDetail {
                        user_id: r.get(1)?,
                        reason: r.get(2)?,
                        created_at: r.get(3)?,
                    },
                ))
            })
            .map_err(|e| AppError::Internal(format!("query report details: {e}")))?;

        let mut details_by_rec: HashMap<String, Vec<AdminReportDetail>> = HashMap::new();
        for row in detail_rows {
            let (rid, detail) =
                row.map_err(|e| AppError::Internal(format!("row report details: {e}")))?;
            details_by_rec.entry(rid).or_default().push(detail);
        }

        let items = rec_rows
            .into_iter()
            .map(|(recording_id, book, chapter, verse)| {
                let text = bible
                    .get_verse(&book, chapter, verse)
                    .map(|v| v.text.clone())
                    .unwrap_or_default();
                let reports = details_by_rec.remove(&recording_id).unwrap_or_default();
                AdminReportItem {
                    audio_url: audio_url(&recording_id),
                    recording_id,
                    book,
                    chapter,
                    verse,
                    text,
                    reports,
                }
            })
            .collect();

        Ok(Paginated {
            items,
            total: total as u64,
        })
    }

    pub fn dismiss_reports(&self, recording_id: &str) -> Result<bool, AppError> {
        let conn = self.lock()?;
        let exists: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM recordings WHERE id = ?1",
                params![recording_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| AppError::Internal(format!("check recording exists: {e}")))?;
        if exists.is_none() {
            return Ok(false);
        }
        conn.execute(
            "UPDATE reports SET dismissed = 1 WHERE recording_id = ?1 AND dismissed = 0",
            params![recording_id],
        )
        .map_err(|e| AppError::Internal(format!("dismiss reports: {e}")))?;
        Ok(true)
    }

    pub fn get_stream_range(&self) -> Result<Option<PersistedStreamRange>, AppError> {
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT mode, start_book, start_chapter, end_book, end_chapter
                 FROM stream_config WHERE id = 1",
                [],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, Option<u32>>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<u32>>(4)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| AppError::Internal(format!("get stream config: {e}")))?;

        let Some((mode, sb, sc, eb, ec)) = row else {
            return Ok(None);
        };

        match StreamRangeMode::parse(&mode)? {
            StreamRangeMode::Full => Ok(Some(PersistedStreamRange::Full)),
            StreamRangeMode::Range => match (sb, sc, eb, ec) {
                (Some(sb), Some(sc), Some(eb), Some(ec)) => Ok(Some(PersistedStreamRange::Range {
                    start: ChapterRef {
                        book: sb,
                        chapter: sc,
                    },
                    end: ChapterRef {
                        book: eb,
                        chapter: ec,
                    },
                })),
                _ => Err(AppError::Internal("corrupt stream_config row".into())),
            },
        }
    }

    pub fn set_stream_range(&self, config: &PersistedStreamRange) -> Result<(), AppError> {
        let conn = self.lock()?;
        let now = Utc::now().to_rfc3339();
        match config {
            PersistedStreamRange::Full => {
                conn.execute(
                    "INSERT INTO stream_config
                     (id, mode, start_book, start_chapter, end_book, end_chapter, updated_at)
                     VALUES (1, 'full', NULL, NULL, NULL, NULL, ?1)
                     ON CONFLICT(id) DO UPDATE SET
                        mode = excluded.mode,
                        start_book = NULL,
                        start_chapter = NULL,
                        end_book = NULL,
                        end_chapter = NULL,
                        updated_at = excluded.updated_at",
                    params![now],
                )
                .map_err(|e| AppError::Internal(format!("set stream config full: {e}")))?;
            }
            PersistedStreamRange::Range { start, end } => {
                conn.execute(
                    "INSERT INTO stream_config
                     (id, mode, start_book, start_chapter, end_book, end_chapter, updated_at)
                     VALUES (1, 'range', ?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT(id) DO UPDATE SET
                        mode = excluded.mode,
                        start_book = excluded.start_book,
                        start_chapter = excluded.start_chapter,
                        end_book = excluded.end_book,
                        end_chapter = excluded.end_chapter,
                        updated_at = excluded.updated_at",
                    params![start.book, start.chapter, end.book, end.chapter, now],
                )
                .map_err(|e| AppError::Internal(format!("set stream config range: {e}")))?;
            }
        }
        Ok(())
    }

    pub fn get_stream_timing(&self) -> Result<StreamTimingConfig, AppError> {
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT mode, fixed_seconds, wpm
                 FROM stream_timing_config WHERE id = 1",
                [],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, u32>(1)?,
                        r.get::<_, u32>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| AppError::Internal(format!("get stream timing config: {e}")))?;

        let Some((mode, fixed_seconds, wpm)) = row else {
            return Ok(StreamTimingConfig::default());
        };

        Ok(StreamTimingConfig {
            mode: StreamTimingMode::parse(&mode)?,
            fixed_seconds,
            wpm,
        })
    }

    pub fn set_stream_timing(&self, config: &StreamTimingConfig) -> Result<(), AppError> {
        let conn = self.lock()?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO stream_timing_config (id, mode, fixed_seconds, wpm, updated_at)
             VALUES (1, ?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET
                mode = excluded.mode,
                fixed_seconds = excluded.fixed_seconds,
                wpm = excluded.wpm,
                updated_at = excluded.updated_at",
            params![config.mode.as_str(), config.fixed_seconds, config.wpm, now],
        )
        .map_err(|e| AppError::Internal(format!("set stream timing config: {e}")))?;
        Ok(())
    }

    pub fn count_listens_for_verse(
        &self,
        book: &str,
        chapter: u32,
        verse: u32,
    ) -> Result<u64, AppError> {
        let conn = self.lock()?;
        let count: i64 = conn
            .query_row(
                "SELECT listen_count FROM verse_listens
                 WHERE book = ?1 AND chapter = ?2 AND verse = ?3",
                params![book, chapter, verse],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| AppError::Internal(format!("count verse listens: {e}")))?
            .unwrap_or(0);
        Ok(count as u64)
    }

    pub fn global_recording_stats(&self) -> Result<(u64, u64), AppError> {
        let conn = self.lock()?;
        let total_recordings: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM recordings WHERE status = 'accepted'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Internal(format!("global total recordings: {e}")))?;
        let recorded_verses: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM (
                     SELECT DISTINCT book, chapter, verse FROM recordings WHERE status = 'accepted'
                 )",
                [],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Internal(format!("global recorded verses: {e}")))?;
        Ok((total_recordings as u64, recorded_verses as u64))
    }

    pub fn global_total_listens(&self) -> Result<u64, AppError> {
        let conn = self.lock()?;
        let total_listens: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(listen_count), 0) FROM verse_listens",
                [],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Internal(format!("global total listens: {e}")))?;
        Ok(total_listens as u64)
    }

    pub fn increment_listen(
        &self,
        user_id: &str,
        book: &str,
        chapter: u32,
        verse: u32,
    ) -> Result<(), AppError> {
        self.increment_listens_batch(&[(Some(user_id.to_string()), book.to_string(), chapter, verse)])
    }

    pub fn increment_listens_batch(
        &self,
        items: &[(Option<String>, String, u32, u32)],
    ) -> Result<(), AppError> {
        if items.is_empty() {
            return Ok(());
        }
        let mut conn = self.lock()?;
        let tx = conn
            .transaction()
            .map_err(|e| AppError::Internal(format!("begin listens tx: {e}")))?;
        {
            let mut verse_stmt = tx
                .prepare_cached(
                    "INSERT INTO verse_listens (book, chapter, verse, listen_count)
                     VALUES (?1, ?2, ?3, 1)
                     ON CONFLICT(book, chapter, verse)
                     DO UPDATE SET listen_count = listen_count + 1",
                )
                .map_err(|e| AppError::Internal(format!("prepare verse listens batch: {e}")))?;
            let mut user_stmt = tx
                .prepare_cached(
                    "INSERT INTO listens (user_id, book, chapter, verse, listen_count)
                     VALUES (?1, ?2, ?3, ?4, 1)
                     ON CONFLICT(user_id, book, chapter, verse)
                     DO UPDATE SET listen_count = listen_count + 1",
                )
                .map_err(|e| AppError::Internal(format!("prepare listens batch: {e}")))?;
            for (user_id, book, chapter, verse) in items {
                if let Err(e) = verse_stmt.execute(params![book, chapter, verse]) {
                    tracing::warn!(book = %book, chapter, verse, error = %e, "failed to increment verse listen");
                }
                if let Some(uid) = user_id {
                    if let Err(e) = user_stmt.execute(params![uid, book, chapter, verse]) {
                        tracing::warn!(user_id = %uid, error = %e, "failed to increment listen");
                    }
                }
            }
        }
        tx.commit()
            .map_err(|e| AppError::Internal(format!("commit listens tx: {e}")))?;
        Ok(())
    }

    pub fn profile_stats(&self, user_id: &str) -> Result<ProfileStatsResponse, AppError> {
        let conn = self.lock()?;
        let total_recordings: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM recordings WHERE user_id = ?1",
                params![user_id],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Internal(format!("profile total recordings: {e}")))?;
        let unique_recordings: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM (
                     SELECT DISTINCT book, chapter, verse FROM recordings WHERE user_id = ?1
                 )",
                params![user_id],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Internal(format!("profile unique recordings: {e}")))?;
        let (total_listens, unique_listens): (i64, i64) = conn
            .query_row(
                "SELECT COALESCE(SUM(listen_count), 0), COUNT(*)
                 FROM listens WHERE user_id = ?1 AND listen_count > 0",
                params![user_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| AppError::Internal(format!("profile listens: {e}")))?;
        Ok(ProfileStatsResponse {
            total_recordings: total_recordings as u64,
            unique_recordings: unique_recordings as u64,
            total_listens: total_listens as u64,
            unique_listens: unique_listens as u64,
            total_verses: 0,
        })
    }

    pub fn profile_verse_stats(
        &self,
        user_id: &str,
        book: &str,
        chapter: u32,
        verse: u32,
    ) -> Result<(u64, u64), AppError> {
        let conn = self.lock()?;
        let recording_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM recordings
                 WHERE user_id = ?1 AND book = ?2 AND chapter = ?3 AND verse = ?4",
                params![user_id, book, chapter, verse],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Internal(format!("profile verse rec count: {e}")))?;
        let listen_count: i64 = conn
            .query_row(
                "SELECT COALESCE((
                     SELECT listen_count FROM listens
                     WHERE user_id = ?1 AND book = ?2 AND chapter = ?3 AND verse = ?4
                 ), 0)",
                params![user_id, book, chapter, verse],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Internal(format!("profile verse listen count: {e}")))?;
        Ok((recording_count as u64, listen_count as u64))
    }
}

fn ensure_feedback_allowed(conn: &Connection, recording_id: &str) -> Result<(), AppError> {
    let status: Option<String> = conn
        .query_row(
            "SELECT status FROM recordings WHERE id = ?1",
            params![recording_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| AppError::Internal(format!("check recording status: {e}")))?;
    match status.as_deref() {
        None => Err(AppError::NotFound("recording not found".into())),
        Some("rejected") => Err(AppError::Forbidden(
            "feedback is not allowed on rejected recordings".into(),
        )),
        _ => Ok(()),
    }
}

fn vote_counts(conn: &Connection, recording_id: &str) -> Result<(u64, u64), AppError> {
    let likes: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM votes WHERE recording_id = ?1 AND vote = 'like'",
            params![recording_id],
            |r| r.get(0),
        )
        .map_err(|e| AppError::Internal(format!("count likes: {e}")))?;
    let dislikes: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM votes WHERE recording_id = ?1 AND vote = 'dislike'",
            params![recording_id],
            |r| r.get(0),
        )
        .map_err(|e| AppError::Internal(format!("count dislikes: {e}")))?;
    Ok((likes as u64, dislikes as u64))
}

fn clamp_i64(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

fn parse_db_status(col: usize, s: &str) -> rusqlite::Result<RecordingStatus> {
    RecordingStatus::parse(s).map_err(|_| {
        rusqlite::Error::FromSqlConversionFailure(
            col,
            rusqlite::types::Type::Text,
            format!("invalid recording status: {s}").into(),
        )
    })
}

fn row_to_user(row: &rusqlite::Row<'_>) -> rusqlite::Result<UserRecord> {
    let role_str: String = row.get(3)?;
    let role = Role::parse(&role_str).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            3,
            rusqlite::types::Type::Text,
            format!("invalid user role: {role_str}").into(),
        )
    })?;
    let gender_str: Option<String> = row.get(5)?;
    let gender = match gender_str.as_deref() {
        Some(g) => Some(Gender::parse(g).map_err(|_| {
            rusqlite::Error::FromSqlConversionFailure(
                5,
                rusqlite::types::Type::Text,
                format!("invalid gender: {g}").into(),
            )
        })?),
        None => None,
    };
    Ok(UserRecord {
        id: row.get(0)?,
        username: row.get(1)?,
        password_hash: row.get(2)?,
        role,
        name: row.get(4)?,
        gender,
        country: row.get(6)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bible::VerseEntry;
    use proptest::prelude::*;
    use std::collections::{BTreeMap, BTreeSet};

    fn small_bible() -> BibleCatalog {
        BibleCatalog::from_entries(vec![
            VerseEntry {
                book: "Genesis".into(),
                chapter: 1,
                verse: 1,
                text: "v1".into(),
            },
            VerseEntry {
                book: "Genesis".into(),
                chapter: 1,
                verse: 2,
                text: "v2".into(),
            },
            VerseEntry {
                book: "Genesis".into(),
                chapter: 1,
                verse: 3,
                text: "v3".into(),
            },
            VerseEntry {
                book: "John".into(),
                chapter: 3,
                verse: 16,
                text: "v4".into(),
            },
        ])
    }

    #[derive(Debug, Clone)]
    enum VoteAction {
        Like(usize),
        Dislike(usize),
        Remove(usize),
    }

    fn vote_action_strategy(n_users: usize) -> impl Strategy<Value = VoteAction> {
        prop_oneof![
            (0..n_users).prop_map(VoteAction::Like),
            (0..n_users).prop_map(VoteAction::Dislike),
            (0..n_users).prop_map(VoteAction::Remove),
        ]
    }

    #[derive(Debug, Clone)]
    enum ReportAction {
        Report(usize, Option<String>),
        Dismiss,
    }

    fn report_action_strategy(n_users: usize) -> impl Strategy<Value = ReportAction> {
        prop_oneof![
            4 => ((0..n_users), proptest::option::of("[a-z ]{1,16}"))
                .prop_map(|(u, r)| ReportAction::Report(u, r)),
            1 => Just(ReportAction::Dismiss),
        ]
    }

    #[derive(Debug, Clone)]
    enum LifecycleAction {
        Create { user: usize, verse: usize, dur: u64 },
        Accept(usize),
        Reject(usize, Option<String>),
        Delete(usize),
    }

    fn lifecycle_strategy() -> impl Strategy<Value = LifecycleAction> {
        prop_oneof![
            4 => (0usize..3, 0usize..4, 100u64..10_000)
                .prop_map(|(user, verse, dur)| LifecycleAction::Create { user, verse, dur }),
            2 => (0usize..20).prop_map(LifecycleAction::Accept),
            2 => (0usize..20, proptest::option::of("[a-z]{1,10}"))
                .prop_map(|(i, r)| LifecycleAction::Reject(i, r)),
            1 => (0usize..20).prop_map(LifecycleAction::Delete),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn vote_state_machine_invariants(actions in proptest::collection::vec(vote_action_strategy(5), 1..40)) {
            let db = Db::open_in_memory().unwrap();
            let mut users = Vec::new();
            for i in 0..5 {
                users.push(db.create_user(&format!("u{i}"), "h", Role::User).unwrap().id);
            }
            let rec_id = Uuid::new_v4().to_string();
            db.create_recording(&rec_id, &users[0], "Genesis", 1, 1, 1000).unwrap();

            let mut model: HashMap<usize, VoteKind> = HashMap::new();
            for act in actions {
                let res = match act {
                    VoteAction::Like(u) => {
                        model.insert(u, VoteKind::Like);
                        db.set_vote(&rec_id, &users[u], VoteKind::Like).unwrap()
                    }
                    VoteAction::Dislike(u) => {
                        model.insert(u, VoteKind::Dislike);
                        db.set_vote(&rec_id, &users[u], VoteKind::Dislike).unwrap()
                    }
                    VoteAction::Remove(u) => {
                        model.remove(&u);
                        db.delete_vote(&rec_id, &users[u]).unwrap()
                    }
                };
                let expected_likes = model.values().filter(|&&v| v == VoteKind::Like).count() as u64;
                let expected_dislikes = model.values().filter(|&&v| v == VoteKind::Dislike).count() as u64;
                prop_assert_eq!(res.likes, expected_likes);
                prop_assert_eq!(res.dislikes, expected_dislikes);
                prop_assert!(res.likes + res.dislikes <= 5);
            }
        }

        #[test]
        fn report_dedup_and_dismiss_preserve_status(
            actions in proptest::collection::vec(report_action_strategy(5), 1..30),
            accepted in any::<bool>()
        ) {
            let db = Db::open_in_memory().unwrap();
            let bible = small_bible();
            let mut users = Vec::new();
            for i in 0..5 {
                users.push(db.create_user(&format!("u{i}"), "h", Role::User).unwrap().id);
            }
            let rec_id = Uuid::new_v4().to_string();
            db.create_recording(&rec_id, &users[0], "Genesis", 1, 1, 1000).unwrap();
            let expected_status = if accepted {
                db.accept_recording(&rec_id).unwrap();
                RecordingStatus::Accepted
            } else {
                RecordingStatus::Pending
            };

            let mut active_reporters: BTreeSet<usize> = BTreeSet::new();
            for act in actions {
                match act {
                    ReportAction::Report(u, reason) => {
                        db.report_recording(&rec_id, &users[u], reason).unwrap();
                        active_reporters.insert(u);
                    }
                    ReportAction::Dismiss => {
                        prop_assert!(db.dismiss_reports(&rec_id).unwrap());
                        active_reporters.clear();
                    }
                }
                let list = db.admin_list_reports(20, 0, &bible).unwrap();
                if active_reporters.is_empty() {
                    prop_assert_eq!(list.total, 0);
                    prop_assert!(list.items.is_empty());
                } else {
                    prop_assert_eq!(list.total, 1);
                    prop_assert_eq!(list.items[0].reports.len(), active_reporters.len());
                }
                prop_assert_eq!(db.get_recording_meta(&rec_id).unwrap().unwrap().status, expected_status);
            }
        }

        #[test]
        fn recording_lifecycle_stats_and_visibility_invariants(
            actions in proptest::collection::vec(lifecycle_strategy(), 1..35)
        ) {
            let db = Db::open_in_memory().unwrap();
            let bible = small_bible();
            let users: Vec<String> = (0..3)
                .map(|i| db.create_user(&format!("u{i}"), "h", Role::User).unwrap().id)
                .collect();

            let mut recs: Vec<(String, usize, usize, RecordingStatus)> = Vec::new();
            for act in actions {
                match act {
                    LifecycleAction::Create { user, verse, dur } => {
                        let v = bible.at_index(verse).unwrap();
                        let id = Uuid::new_v4().to_string();
                        db.create_recording(&id, &users[user], &v.book, v.chapter, v.verse, dur).unwrap();
                        recs.push((id, user, verse, RecordingStatus::Pending));
                    }
                    LifecycleAction::Accept(idx) if !recs.is_empty() => {
                        let i = idx % recs.len();
                        db.accept_recording(&recs[i].0).unwrap();
                        recs[i].3 = RecordingStatus::Accepted;
                    }
                    LifecycleAction::Reject(idx, reason) if !recs.is_empty() => {
                        let i = idx % recs.len();
                        db.reject_recording(&recs[i].0, reason.as_deref()).unwrap();
                        recs[i].3 = RecordingStatus::Rejected;
                    }
                    LifecycleAction::Delete(idx) if !recs.is_empty() => {
                        let i = idx % recs.len();
                        let (id, _, _, _) = recs.remove(i);
                        prop_assert!(db.delete_recording(&id).unwrap());
                    }
                    _ => {}
                }

                let expected_accepted = recs.iter().filter(|r| r.3 == RecordingStatus::Accepted).count() as u64;
                let expected_recorded_verses: BTreeSet<usize> = recs
                    .iter()
                    .filter(|r| r.3 == RecordingStatus::Accepted)
                    .map(|r| r.2)
                    .collect();
                let (tot_rec, rec_verses) = db.global_recording_stats().unwrap();
                prop_assert_eq!(tot_rec, expected_accepted);
                prop_assert_eq!(rec_verses, expected_recorded_verses.len() as u64);

                let feed = db.list_feed_recordings(FeedSort::Newest, 100, 0, None, &bible).unwrap();
                let expected_feed = recs.iter().filter(|r| r.3 != RecordingStatus::Rejected).count() as u64;
                prop_assert_eq!(feed.total, expected_feed);

                let unrec = db.random_unrecorded_verse(&bible).unwrap();
                if expected_recorded_verses.len() == bible.total_verses() {
                    prop_assert!(unrec.is_none());
                } else {
                    let chosen = unrec.unwrap();
                    let chosen_idx = bible.index_of(&chosen.book, chosen.chapter, chosen.verse).unwrap();
                    prop_assert!(!expected_recorded_verses.contains(&chosen_idx));
                }

                for (u_idx, uid) in users.iter().enumerate() {
                    let expected_user_recs = recs.iter().filter(|r| r.1 == u_idx).count() as u64;
                    let expected_unique_user_recs = recs
                        .iter()
                        .filter(|r| r.1 == u_idx)
                        .map(|r| r.2)
                        .collect::<BTreeSet<_>>()
                        .len() as u64;
                    let pstats = db.profile_stats(uid).unwrap();
                    prop_assert_eq!(pstats.total_recordings, expected_user_recs);
                    prop_assert_eq!(pstats.unique_recordings, expected_unique_user_recs);
                }
            }
        }

        #[test]
        fn listen_counts_invariant(
            events in proptest::collection::vec((0usize..4, 0usize..2), 1..40)
        ) {
            let db = Db::open_in_memory().unwrap();
            let bible = small_bible();
            let users: Vec<String> = (0..2)
                .map(|i| db.create_user(&format!("u{i}"), "h", Role::User).unwrap().id)
                .collect();
            let mut counts: BTreeMap<(usize, usize), u64> = BTreeMap::new();

            for (v_idx, u_idx) in events {
                let v = bible.at_index(v_idx).unwrap();
                db.increment_listen(&users[u_idx], &v.book, v.chapter, v.verse).unwrap();
                *counts.entry((u_idx, v_idx)).or_insert(0) += 1;
            }

            for (u_idx, uid) in users.iter().enumerate() {
                let stats = db.profile_stats(uid).unwrap();
                let expected_total: u64 = counts
                    .iter()
                    .filter(|((u, _), _)| *u == u_idx)
                    .map(|(_, &c)| c)
                    .sum();
                let expected_unique = counts.keys().filter(|(u, _)| *u == u_idx).count() as u64;
                prop_assert_eq!(stats.total_listens, expected_total);
                prop_assert_eq!(stats.unique_listens, expected_unique);
                prop_assert!(stats.unique_listens <= stats.total_listens);

                for v_idx in 0..4 {
                    let v = bible.at_index(v_idx).unwrap();
                    let (_, lc) = db.profile_verse_stats(uid, &v.book, v.chapter, v.verse).unwrap();
                    prop_assert_eq!(lc, *counts.get(&(u_idx, v_idx)).unwrap_or(&0));
                }
            }
        }

        #[test]
        fn admin_pagination_filtering_and_sorting(
            likes_per_rec in proptest::collection::vec(0usize..4, 1..12),
            min_likes in 0u64..4,
            limit in 0u64..15,
            offset in 0u64..15,
            sort_idx in 0usize..5
        ) {
            let db = Db::open_in_memory().unwrap();
            let bible = small_bible();
            let voters: Vec<String> = (0..4)
                .map(|i| db.create_user(&format!("v{i}"), "h", Role::User).unwrap().id)
                .collect();

            for (i, &n_likes) in likes_per_rec.iter().enumerate() {
                let rid = format!("rec-{i:02}");
                db.create_recording(&rid, &voters[0], "Genesis", 1, 1, 1000).unwrap();
                for voter in voters.iter().take(n_likes) {
                    db.set_vote(&rid, voter, VoteKind::Like).unwrap();
                }
            }

            let sorts = [
                AdminRecordingSort::Newest,
                AdminRecordingSort::Oldest,
                AdminRecordingSort::LikesDesc,
                AdminRecordingSort::DislikesDesc,
                AdminRecordingSort::ReportsDesc,
            ];
            let sort = sorts[sort_idx];
            let page = db.admin_list_recordings(
                AdminRecordingFilter {
                    status: Some(RecordingStatus::Pending),
                    min_likes: Some(min_likes),
                    min_dislikes: None,
                    min_reports: None,
                    sort: Some(sort),
                    limit,
                    offset,
                },
                &bible,
            ).unwrap();

            let expected_total = likes_per_rec.iter().filter(|&&l| (l as u64) >= min_likes).count() as u64;
            prop_assert_eq!(page.total, expected_total);
            prop_assert_eq!(
                page.items.len() as u64,
                expected_total.saturating_sub(offset).min(limit)
            );
            for item in &page.items {
                prop_assert!(item.likes >= min_likes);
                prop_assert_eq!(item.status, RecordingStatus::Pending);
            }
            if sort == AdminRecordingSort::LikesDesc {
                for w in page.items.windows(2) {
                    prop_assert!(w[0].likes >= w[1].likes);
                }
            }
        }

        #[test]
        fn profile_patch_semantics_invariant(
            ops in proptest::collection::vec(
                (
                    prop_oneof![Just(PatchField::Missing), Just(PatchField::Null), "[A-Za-z]{1,12}".prop_map(PatchField::Value)],
                    prop_oneof![Just(PatchField::Missing), Just(PatchField::Null), Just(PatchField::Value(Gender::Male)), Just(PatchField::Value(Gender::Female))],
                    prop_oneof![Just(PatchField::Missing), Just(PatchField::Null), "[A-Z]{2}".prop_map(PatchField::Value)],
                ),
                1..20
            )
        ) {
            let db = Db::open_in_memory().unwrap();
            let user = db.create_user("patcher", "h", Role::User).unwrap();
            let mut exp_name: Option<String> = None;
            let mut exp_gender: Option<Gender> = None;
            let mut exp_country: Option<String> = None;

            for (name, gender, country) in ops {
                if let PatchField::Null = &name { exp_name = None; }
                else if let PatchField::Value(v) = &name { exp_name = Some(v.clone()); }
                if let PatchField::Null = &gender { exp_gender = None; }
                else if let PatchField::Value(v) = &gender { exp_gender = Some(*v); }
                if let PatchField::Null = &country { exp_country = None; }
                else if let PatchField::Value(v) = &country { exp_country = Some(v.clone()); }

                let updated = db.update_profile(&user.id, ProfilePatch { name, gender, country }).unwrap();
                prop_assert_eq!(updated.name, exp_name.clone());
                prop_assert_eq!(updated.gender, exp_gender);
                prop_assert_eq!(updated.country, exp_country.clone());
            }
        }
    }

    #[test]
    fn stream_range_persistence_roundtrip() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.get_stream_range().unwrap(), None);

        let range = PersistedStreamRange::Range {
            start: ChapterRef {
                book: "John".into(),
                chapter: 1,
            },
            end: ChapterRef {
                book: "John".into(),
                chapter: 1,
            },
        };
        db.set_stream_range(&range).unwrap();
        assert_eq!(db.get_stream_range().unwrap(), Some(range));

        db.set_stream_range(&PersistedStreamRange::Full).unwrap();
        assert_eq!(db.get_stream_range().unwrap(), Some(PersistedStreamRange::Full));
    }

    #[test]
    fn stream_timing_persistence_roundtrip() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.get_stream_timing().unwrap(), StreamTimingConfig::default());

        let custom = StreamTimingConfig {
            mode: StreamTimingMode::FixedSeconds,
            fixed_seconds: 3,
            wpm: 150,
        };
        db.set_stream_timing(&custom).unwrap();
        assert_eq!(db.get_stream_timing().unwrap(), custom);

        let wpm_cfg = StreamTimingConfig {
            mode: StreamTimingMode::Wpm,
            fixed_seconds: 2,
            wpm: 90,
        };
        db.set_stream_timing(&wpm_cfg).unwrap();
        assert_eq!(db.get_stream_timing().unwrap(), wpm_cfg);
    }
}

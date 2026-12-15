use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use backend::{
    AppState,
    auth::{PasswordConfig, hash_session_token},
    bible::{BibleCatalog, VerseEntry},
    build_router,
    db::Db,
    models::{Role, StreamVersePayload},
    stream::VerseStreamHub,
    webm::{MAX_AUDIO_BYTES, build_webm_from_clusters, build_webm_with_duration},
};
use http_body_util::BodyExt;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use tempfile::TempDir;
use tower::ServiceExt;

struct SqliteTestHarness {
    router: Router,
    state: AppState,
    db_path: PathBuf,
    audio_dir: PathBuf,
    _dir: TempDir,
}

impl SqliteTestHarness {
    fn new(bible: BibleCatalog, stream_default_ms: u64) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let audio_dir = dir.path().join("audio");
        let db = Db::open(&db_path).unwrap();
        let bible = Arc::new(bible);
        let stream = VerseStreamHub::start(db.clone(), Arc::clone(&bible), stream_default_ms);
        let state = AppState {
            db,
            bible,
            stream,
            audio_dir: audio_dir.clone(),
            password_cfg: PasswordConfig::fast_for_tests(),
            cookie_secure: false,
        };
        let router = build_router(state.clone());
        Self {
            router,
            state,
            db_path,
            audio_dir,
            _dir: dir,
        }
    }

    fn canonical() -> Self {
        Self::new(BibleCatalog::canonical_nlt(), 1000)
    }

    fn tiny(stream_default_ms: u64) -> Self {
        Self::new(
            BibleCatalog::from_entries(vec![
                VerseEntry {
                    book: "Genesis".into(),
                    chapter: 1,
                    verse: 1,
                    text: "In the beginning God created the heavens and the earth.".into(),
                },
                VerseEntry {
                    book: "Genesis".into(),
                    chapter: 1,
                    verse: 2,
                    text: "The earth was formless and empty.".into(),
                },
                VerseEntry {
                    book: "John".into(),
                    chapter: 3,
                    verse: 16,
                    text: "For this is how God loved the world.".into(),
                },
            ]),
            stream_default_ms,
        )
    }

    fn sqlite(&self) -> Connection {
        Connection::open(&self.db_path).unwrap()
    }

    fn count(&self, sql: &str) -> i64 {
        self.sqlite().query_row(sql, [], |r| r.get(0)).unwrap()
    }

    async fn send(&self, req: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
        let resp = self.router.clone().oneshot(req).await.unwrap();
        let status = resp.status();
        let headers = resp.headers().clone();
        let bytes = resp
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec();
        (status, headers, bytes)
    }

    async fn json_req(
        &self,
        method: Method,
        uri: &str,
        cookie: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, HeaderMap, Value) {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(c) = cookie {
            builder = builder.header(header::COOKIE, c);
        }
        let req = match body {
            Some(v) => builder
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(v.to_string()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        let (status, headers, bytes) = self.send(req).await;
        let val = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(Value::Null)
        };
        (status, headers, val)
    }

    fn cookie_pair_and_token(headers: &HeaderMap) -> (String, String) {
        let raw = headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
        assert!(raw.contains("HttpOnly"));
        let pair = raw.split(';').next().unwrap().to_string();
        let token = pair.strip_prefix("session=").unwrap().to_string();
        (pair, token)
    }

    async fn register(&self, username: &str, password: &str) -> (String, String, String) {
        let (st, headers, val) = self
            .json_req(
                Method::POST,
                "/api/auth/register",
                None,
                Some(json!({
                    "username": username,
                    "password": password,
                    "name": username,
                    "gender": "male",
                    "country": "United States"
                })),
            )
            .await;
        assert_eq!(st, StatusCode::CREATED);
        let (cookie, token) = Self::cookie_pair_and_token(&headers);
        (val["id"].as_str().unwrap().to_string(), cookie, token)
    }

    async fn register_admin(&self, username: &str, password: &str) -> (String, String, String) {
        let (id, cookie, token) = self.register(username, password).await;
        self.state.db.set_user_role(&id, Role::Admin).unwrap();
        (id, cookie, token)
    }

    async fn upload_recording(
        &self,
        cookie: Option<&str>,
        book: &str,
        chapter: u32,
        verse: u32,
        content_type: &str,
        audio_bytes: &[u8],
    ) -> (StatusCode, Value) {
        let boundary = "----SqliteTestBoundary987654";
        let mut body = Vec::new();
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            b"Content-Disposition: form-data; name=\"audio\"; filename=\"clip.webm\"\r\n",
        );
        body.extend_from_slice(format!("Content-Type: {content_type}\r\n\r\n").as_bytes());
        body.extend_from_slice(audio_bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        let mut builder = Request::builder()
            .method(Method::POST)
            .uri(format!("/api/verses/{book}/{chapter}/{verse}/recordings"))
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            );
        if let Some(c) = cookie {
            builder = builder.header(header::COOKIE, c);
        }
        let (status, _, bytes) = self.send(builder.body(Body::from(body)).unwrap()).await;
        let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, val)
    }
}

#[tokio::test]
async fn auth_and_profile_endpoints_verify_sqlite_rows() {
    let app = SqliteTestHarness::canonical();
    assert_eq!(app.count("SELECT COUNT(*) FROM users"), 0);
    assert_eq!(app.count("SELECT COUNT(*) FROM sessions"), 0);

    // Invalid register leaves SQLite untouched
    for bad_payload in [
        json!({ "username": "", "password": "pw", "name": "Alice", "gender": "female", "country": "United States" }),
        json!({ "username": "alice", "password": "pw", "name": "", "gender": "female", "country": "United States" }),
        json!({ "username": "alice", "password": "pw", "name": "Alice", "gender": "", "country": "United States" }),
        json!({ "username": "alice", "password": "pw", "name": "Alice", "gender": "female", "country": "" }),
    ] {
        let (st, _, _) = app
            .json_req(
                Method::POST,
                "/api/auth/register",
                None,
                Some(bad_payload),
            )
            .await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
    }
    assert_eq!(app.count("SELECT COUNT(*) FROM users"), 0);
    assert_eq!(app.count("SELECT COUNT(*) FROM sessions"), 0);

    // POST /api/auth/register inserts hashed user + session row
    let (uid, cookie1, token1) = app.register("alice", "s3cr3t!").await;
    assert_eq!(app.count("SELECT COUNT(*) FROM users"), 1);
    assert_eq!(app.count("SELECT COUNT(*) FROM sessions"), 1);

    {
        struct DbUserRow {
            username: String,
            password_hash: String,
            role: String,
            name: Option<String>,
            gender: Option<String>,
            country: Option<String>,
        }
        let conn = app.sqlite();
        let row = conn
            .query_row(
                "SELECT username, password_hash, role, name, gender, country
                 FROM users WHERE id = ?1",
                params![uid],
                |r| {
                    Ok(DbUserRow {
                        username: r.get(0)?,
                        password_hash: r.get(1)?,
                        role: r.get(2)?,
                        name: r.get(3)?,
                        gender: r.get(4)?,
                        country: r.get(5)?,
                    })
                },
            )
            .unwrap();
        assert_eq!(row.username, "alice");
        assert!(row.password_hash.starts_with("$argon2id$"));
        assert_ne!(row.password_hash, "s3cr3t!");
        assert_eq!(row.role, "user");
        assert_eq!(
            (row.name, row.gender, row.country),
            (
                Some("alice".into()),
                Some("male".into()),
                Some("United States".into())
            )
        );

        let raw_match: Option<String> = conn
            .query_row(
                "SELECT user_id FROM sessions WHERE token = ?1",
                params![token1],
                |r| r.get(0),
            )
            .optional()
            .unwrap();
        assert!(
            raw_match.is_none(),
            "plaintext session token must not be stored"
        );

        let sess_uid: String = conn
            .query_row(
                "SELECT user_id FROM sessions WHERE token = ?1",
                params![hash_session_token(&token1)],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(sess_uid, uid);
    }

    // Duplicate register -> 409 and no extra rows in SQLite
    let (st, _, _) = app
        .json_req(
            Method::POST,
            "/api/auth/register",
            None,
            Some(json!({
                "username": "alice",
                "password": "other",
                "name": "Alice",
                "gender": "female",
                "country": "Canada"
            })),
        )
        .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(app.count("SELECT COUNT(*) FROM users"), 1);
    assert_eq!(app.count("SELECT COUNT(*) FROM sessions"), 1);

    // POST /api/auth/login with bad password -> 401, no new session
    let (st, _, _) = app
        .json_req(
            Method::POST,
            "/api/auth/login",
            None,
            Some(json!({ "username": "alice", "password": "wrong" })),
        )
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(app.count("SELECT COUNT(*) FROM sessions"), 1);

    // POST /api/auth/login with valid credentials adds a second session row
    let (st, headers, login_val) = app
        .json_req(
            Method::POST,
            "/api/auth/login",
            None,
            Some(json!({ "username": "alice", "password": "s3cr3t!" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(login_val["id"], uid);
    let (cookie2, token2) = SqliteTestHarness::cookie_pair_and_token(&headers);
    assert_ne!(token1, token2);
    assert_eq!(app.count("SELECT COUNT(*) FROM sessions"), 2);

    // PATCH /api/profile updates exact SQLite columns and rejects invalid gender without mutating DB
    let (st, _, _) = app
        .json_req(
            Method::PATCH,
            "/api/profile",
            Some(&cookie1),
            Some(json!({ "name": "Alice", "gender": "female", "country": "US" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _, _) = app
        .json_req(
            Method::PATCH,
            "/api/profile",
            Some(&cookie1),
            Some(json!({ "gender": "invalid" })),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, _, _) = app
        .json_req(
            Method::PATCH,
            "/api/profile",
            Some(&cookie1),
            Some(json!({ "name": "Alice B", "country": null })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);

    {
        let conn = app.sqlite();
        let row: (Option<String>, Option<String>, Option<String>) = conn
            .query_row(
                "SELECT name, gender, country FROM users WHERE id = ?1",
                params![uid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(
            row,
            (Some("Alice B".into()), Some("female".into()), None)
        );
    }

    // GET /api/auth/me and GET /api/users/{user_id} reflect persisted SQLite columns
    let (st, _, me) = app
        .json_req(Method::GET, "/api/auth/me", Some(&cookie1), None)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(me["name"], "Alice B");
    assert!(me.get("age").is_none());
    assert_eq!(me["gender"], "female");
    assert_eq!(me["country"], Value::Null);
    assert_eq!(me["username"], "alice");

    let (st, _, pub_user) = app
        .json_req(Method::GET, &format!("/api/users/{uid}"), None, None)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        pub_user,
        json!({ "id": uid, "name": "Alice B", "gender": "female", "country": null })
    );

    // POST /api/auth/logout removes ONLY token1 from SQLite sessions; token2 remains active
    let (st, _, _) = app
        .json_req(Method::POST, "/api/auth/logout", Some(&cookie1), None)
        .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    assert_eq!(app.count("SELECT COUNT(*) FROM sessions"), 1);
    {
        let conn = app.sqlite();
        let h1 = hash_session_token(&token1);
        let h2 = hash_session_token(&token2);
        let t1: Option<String> = conn
            .query_row(
                "SELECT token FROM sessions WHERE token = ?1",
                params![h1],
                |r| r.get(0),
            )
            .optional()
            .unwrap();
        let t2: Option<String> = conn
            .query_row(
                "SELECT token FROM sessions WHERE token = ?1",
                params![h2],
                |r| r.get(0),
            )
            .optional()
            .unwrap();
        assert!(t1.is_none());
        assert_eq!(t2.as_deref(), Some(h2.as_str()));
    }
    let (st, _, _) = app
        .json_req(Method::GET, "/api/auth/me", Some(&cookie1), None)
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _, _) = app
        .json_req(Method::GET, "/api/auth/me", Some(&cookie2), None)
        .await;
    assert_eq!(st, StatusCode::OK);

    // Expired session is rejected with 401 and cleaned up from SQLite
    app.sqlite()
        .execute(
            "UPDATE sessions SET created_at = '2020-01-01T00:00:00+00:00' WHERE token = ?1",
            params![hash_session_token(&token2)],
        )
        .unwrap();
    let (st, _, _) = app
        .json_req(Method::GET, "/api/auth/me", Some(&cookie2), None)
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(app.count("SELECT COUNT(*) FROM sessions"), 0);
}

#[tokio::test]
async fn recordings_feedback_admin_and_cascade_delete_verify_sqlite_state() {
    let app = SqliteTestHarness::canonical();
    let (u1_id, u1_cookie, _) = app.register("reader1", "pw").await;
    let (u2_id, u2_cookie, _) = app.register("reader2", "pw").await;
    let (_, admin_cookie, _) = app.register_admin("mod1", "pw").await;

    // Rejected uploads must not insert rows into SQLite recordings
    let bad_dur = build_webm_with_duration(60_001);
    let (st, _) = app
        .upload_recording(Some(&u1_cookie), "John", 3, 16, "audio/webm", &bad_dur)
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = app
        .upload_recording(
            Some(&u1_cookie),
            "John",
            3,
            16,
            "audio/mpeg",
            &build_webm_with_duration(1000),
        )
        .await;
    assert_eq!(st, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let mut big = build_webm_with_duration(1000);
    big.resize(MAX_AUDIO_BYTES + 1, 0);
    let (st, _) = app
        .upload_recording(Some(&u1_cookie), "John", 3, 16, "audio/webm", &big)
        .await;
    assert_eq!(st, StatusCode::PAYLOAD_TOO_LARGE);
    let (st, _) = app
        .upload_recording(
            None,
            "John",
            3,
            16,
            "audio/webm",
            &build_webm_with_duration(1000),
        )
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(app.count("SELECT COUNT(*) FROM recordings"), 0);

    // Valid uploads create pending rows in SQLite + audio files on disk
    let webm1 = build_webm_with_duration(3100);
    let webm2 = build_webm_from_clusters(&[(0, vec![0]), (2500, vec![100])], true);
    let (st, c1) = app
        .upload_recording(Some(&u1_cookie), "John", 3, 16, "audio/webm", &webm1)
        .await;
    assert_eq!(st, StatusCode::CREATED);
    let id1 = c1["id"].as_str().unwrap().to_string();

    let (st, c2) = app
        .upload_recording(Some(&u2_cookie), "John", 3, 16, "audio/webm", &webm2)
        .await;
    assert_eq!(st, StatusCode::CREATED);
    let id2 = c2["id"].as_str().unwrap().to_string();

    assert_eq!(app.count("SELECT COUNT(*) FROM recordings"), 2);
    assert!(app.audio_dir.join(format!("{id1}.webm")).exists());
    assert!(app.audio_dir.join(format!("{id2}.webm")).exists());
    {
        let conn = app.sqlite();
        let row: (String, String, u32, u32, i64, String, Option<String>) = conn
            .query_row(
                "SELECT user_id, book, chapter, verse, duration_ms, status, rejection_reason
                 FROM recordings WHERE id = ?1",
                params![id1],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                    ))
                },
            )
            .unwrap();
        assert_eq!(
            row,
            (
                u1_id.clone(),
                "John".into(),
                3,
                16,
                3100,
                "pending".into(),
                None
            )
        );
    }

    // Votes: like -> duplicate like -> switch to dislike -> delete vote, checking SQLite votes table at each step
    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id1}/like"),
            Some(&u1_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id1}/like"),
            Some(&u1_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(app.count("SELECT COUNT(*) FROM votes"), 1);
    {
        let v: String = app
            .sqlite()
            .query_row(
                "SELECT vote FROM votes WHERE recording_id = ?1 AND user_id = ?2",
                params![id1, u1_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(v, "like");
    }

    // Switch like -> dislike updates row in-place
    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id1}/dislike"),
            Some(&u1_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(app.count("SELECT COUNT(*) FROM votes"), 1);
    {
        let v: String = app
            .sqlite()
            .query_row(
                "SELECT vote FROM votes WHERE recording_id = ?1 AND user_id = ?2",
                params![id1, u1_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(v, "dislike");
    }

    // u2 likes id1; u1 deletes own vote -> only u2's like row remains in SQLite
    app.json_req(
        Method::POST,
        &format!("/api/recordings/{id1}/like"),
        Some(&u2_cookie),
        None,
    )
    .await;
    let (st, _, vdel) = app
        .json_req(
            Method::DELETE,
            &format!("/api/recordings/{id1}/vote"),
            Some(&u1_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        vdel,
        json!({ "id": id1, "likes": 1, "dislikes": 0, "user_vote": null })
    );
    assert_eq!(app.count("SELECT COUNT(*) FROM votes"), 1);

    // Reports: insert with reason, duplicate ignored, empty body report by u2, inspect SQLite reports table
    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id1}/report"),
            Some(&u1_cookie),
            Some(json!({ "reason": "noisy mic" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id1}/report"),
            Some(&u1_cookie),
            Some(json!({ "reason": "duplicate ignored" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id1}/report"),
            Some(&u2_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        app.count("SELECT COUNT(*) FROM reports WHERE dismissed = 0"),
        2
    );
    {
        let conn = app.sqlite();
        let r1: Option<String> = conn
            .query_row(
                "SELECT reason FROM reports WHERE recording_id = ?1 AND user_id = ?2 AND dismissed = 0",
                params![id1, u1_id],
                |r| r.get(0),
            )
            .unwrap();
        let r2: Option<String> = conn
            .query_row(
                "SELECT reason FROM reports WHERE recording_id = ?1 AND user_id = ?2 AND dismissed = 0",
                params![id1, u2_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(r1.as_deref(), Some("noisy mic"));
        assert_eq!(r2, None);
    }

    // GET /api/recordings/feed & GET /api/admin/recordings & GET /api/admin/reports reflect exact SQLite counts
    let (st, _, feed) = app
        .json_req(
            Method::GET,
            "/api/recordings/feed?sort=popular",
            Some(&u2_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(feed["total"], 2);
    assert_eq!(feed["items"][0]["id"], id1);
    assert_eq!(feed["items"][0]["likes"], 1);
    assert_eq!(feed["items"][0]["reports"], 2);
    assert_eq!(feed["items"][0]["user_vote"], "like");

    let (st, _, admin_recs) = app
        .json_req(
            Method::GET,
            "/api/admin/recordings?min_likes=1&min_reports=2&sort=reports_desc",
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(admin_recs["total"], 1);
    assert_eq!(admin_recs["items"][0]["id"], id1);

    let (st, _, admin_reps) = app
        .json_req(
            Method::GET,
            "/api/admin/reports?limit=10&offset=0",
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(admin_reps["total"], 1);
    assert_eq!(
        admin_reps["items"][0]["reports"].as_array().unwrap().len(),
        2
    );

    // POST /api/admin/recordings/{id}/dismiss-reports sets dismissed=1 in SQLite and preserves recording status
    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/admin/recordings/{id1}/dismiss-reports"),
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        app.count("SELECT COUNT(*) FROM reports WHERE dismissed = 0"),
        0
    );
    assert_eq!(
        app.count("SELECT COUNT(*) FROM reports WHERE dismissed = 1"),
        2
    );
    {
        let status: String = app
            .sqlite()
            .query_row(
                "SELECT status FROM recordings WHERE id = ?1",
                params![id1],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "pending");
    }

    // Re-reporting after dismissal creates a new active report (partial unique index)
    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id1}/report"),
            Some(&u1_cookie),
            Some(json!({ "reason": "still noisy" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        app.count("SELECT COUNT(*) FROM reports WHERE dismissed = 0"),
        1
    );
    assert_eq!(app.count("SELECT COUNT(*) FROM reports"), 3);

    // Reject id2 with reason -> verify SQLite status + rejection_reason, then accept id2 -> clears rejection_reason
    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/admin/recordings/{id2}/reject"),
            Some(&admin_cookie),
            Some(json!({ "reason": "clipped ending" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    {
        let row: (String, Option<String>) = app
            .sqlite()
            .query_row(
                "SELECT status, rejection_reason FROM recordings WHERE id = ?1",
                params![id2],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(row, ("rejected".into(), Some("clipped ending".into())));
    }

    // GET /api/profile/recordings & GET /api/recordings/{id}/audio respect rejected status in SQLite
    let (st, _, prof_recs) = app
        .json_req(
            Method::GET,
            "/api/profile/recordings?status=rejected",
            Some(&u2_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(prof_recs["total"], 1);
    assert_eq!(prof_recs["items"][0]["rejection_reason"], "clipped ending");

    let req = Request::builder()
        .method(Method::GET)
        .uri(format!("/api/recordings/{id2}/audio"))
        .header(header::COOKIE, &u1_cookie)
        .body(Body::empty())
        .unwrap();
    let (st, _, _) = app.send(req).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Accept id2 -> status becomes accepted, rejection_reason cleared to NULL
    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/admin/recordings/{id2}/accept"),
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    {
        let row: (String, Option<String>) = app
            .sqlite()
            .query_row(
                "SELECT status, rejection_reason FROM recordings WHERE id = ?1",
                params![id2],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(row, ("accepted".into(), None));
    }

    // Verse, Chapter, Random recording, and Range audio endpoints match SQLite state
    let (st, _, v) = app
        .json_req(Method::GET, "/api/verses/John/3/16", None, None)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["recording_count"], 1);

    let (st, _, ch) = app
        .json_req(Method::GET, "/api/verses/John/3", None, None)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ch["verses"][15]["recording_count"], 1);
    assert_eq!(ch["verses"][0]["recording_count"], 0);

    let (st, _, rrec) = app
        .json_req(
            Method::GET,
            "/api/verses/John/3/16/recordings/random",
            Some(&u2_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(rrec["id"], id2);

    let req = Request::builder()
        .method(Method::GET)
        .uri(format!("/api/recordings/{id2}/audio"))
        .header(header::RANGE, "bytes=0-7")
        .body(Body::empty())
        .unwrap();
    let (st, _, slice) = app.send(req).await;
    assert_eq!(st, StatusCode::PARTIAL_CONTENT);
    assert_eq!(slice, &webm2[0..=7]);

    // DELETE /api/recordings/{id1} by non-owner fails (403) and leaves SQLite rows intact
    let (st, _, _) = app
        .json_req(
            Method::DELETE,
            &format!("/api/recordings/{id1}"),
            Some(&u2_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    assert_eq!(app.count("SELECT COUNT(*) FROM recordings"), 2);
    assert_eq!(app.count("SELECT COUNT(*) FROM votes"), 1);
    assert_eq!(app.count("SELECT COUNT(*) FROM reports"), 3);

    // DELETE /api/recordings/{id1} by owner cascades deletes across votes & reports and removes file
    let (st, _, _) = app
        .json_req(
            Method::DELETE,
            &format!("/api/recordings/{id1}"),
            Some(&u1_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    assert_eq!(app.count("SELECT COUNT(*) FROM recordings"), 1);
    assert_eq!(app.count("SELECT COUNT(*) FROM votes"), 0);
    assert_eq!(app.count("SELECT COUNT(*) FROM reports"), 0);
    assert!(!app.audio_dir.join(format!("{id1}.webm")).exists());
    assert!(app.audio_dir.join(format!("{id2}.webm")).exists());

    // Admin can also delete id2, leaving 0 rows in SQLite and removing file from disk
    let (st, _, _) = app
        .json_req(
            Method::DELETE,
            &format!("/api/recordings/{id2}"),
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    assert_eq!(app.count("SELECT COUNT(*) FROM recordings"), 0);
    assert!(!app.audio_dir.join(format!("{id2}.webm")).exists());
}

#[tokio::test]
async fn verses_stream_and_stats_verify_sqlite_listens_and_aggregates() {
    let app = SqliteTestHarness::tiny(30);
    let (uid, user_cookie, _) = app.register("listener", "pw").await;
    let (_, admin_cookie, _) = app.register_admin("admin", "pw").await;

    // GET /api/verses/books
    let (st, _, books) = app
        .json_req(Method::GET, "/api/verses/books", None, None)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(books.as_array().unwrap().len(), 2);

    // Upload 1 pending recording on Genesis 1:1 and 1 accepted recording on Genesis 1:2
    let webm_pending = build_webm_with_duration(80);
    let webm_accepted = build_webm_with_duration(70);
    let (_, _) = app
        .upload_recording(
            Some(&user_cookie),
            "Genesis",
            1,
            1,
            "audio/webm",
            &webm_pending,
        )
        .await;
    let (_, r2) = app
        .upload_recording(
            Some(&user_cookie),
            "Genesis",
            1,
            2,
            "audio/webm",
            &webm_accepted,
        )
        .await;
    let id2 = r2["id"].as_str().unwrap();
    app.json_req(
        Method::POST,
        &format!("/api/admin/recordings/{id2}/accept"),
        Some(&admin_cookie),
        None,
    )
    .await;

    // GET /api/verses/unrecorded/random must never pick Genesis 1:2 (accepted in SQLite)
    for _ in 0..10 {
        let (st, _, unrec) = app
            .json_req(Method::GET, "/api/verses/unrecorded/random", None, None)
            .await;
        assert_eq!(st, StatusCode::OK);
        assert!(!(unrec["book"] == "Genesis" && unrec["chapter"] == 1 && unrec["verse"] == 2));
    }

    assert_eq!(app.count("SELECT COUNT(*) FROM listens"), 0);

    // Open unauthenticated SSE stream first -> must NOT write to listens table
    let anon_resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/verses/stream")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(anon_resp.status(), StatusCode::OK);
    let mut anon_body = anon_resp.into_body();
    let _ = anon_body.frame().await.unwrap().unwrap();
    drop(anon_body);
    assert_eq!(app.count("SELECT COUNT(*) FROM listens"), 0);

    // Open authenticated SSE stream and consume 4 events (covers all 3 verses + wrap-around)
    let auth_resp = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/verses/stream")
                .header(header::COOKIE, &user_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(auth_resp.status(), StatusCode::OK);

    let mut body = auth_resp.into_body();
    let mut events: Vec<StreamVersePayload> = Vec::new();
    let mut buf = String::new();
    while events.len() < 4 {
        let frame = body.frame().await.unwrap().unwrap();
        if let Ok(data) = frame.into_data() {
            buf.push_str(&String::from_utf8_lossy(&data));
            while let Some(pos) = buf.find("\n\n") {
                let chunk = buf[..pos].to_string();
                buf = buf[pos + 2..].to_string();
                for line in chunk.lines() {
                    if let Some(json_str) = line.strip_prefix("data:") {
                        events.push(serde_json::from_str(json_str.trim()).unwrap());
                    }
                }
            }
        }
    }
    drop(body);

    // Directly query SQLite listens table and verify it matches emitted events and API stats
    let (db_total_listens, db_unique_listens): (i64, i64) = app
        .sqlite()
        .query_row(
            "SELECT COALESCE(SUM(listen_count), 0), COUNT(*) FROM listens WHERE user_id = ?1",
            params![uid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(db_unique_listens, 3);
    assert!(db_total_listens >= 4);

    let db_g1v2_listens: i64 = app
        .sqlite()
        .query_row(
            "SELECT listen_count FROM listens
             WHERE user_id = ?1 AND book = 'Genesis' AND chapter = 1 AND verse = 2",
            params![uid],
            |r| r.get(0),
        )
        .unwrap();
    let db_accepted_total = app.count("SELECT COUNT(*) FROM recordings WHERE status = 'accepted'");
    let db_accepted_verses = app.count(
        "SELECT COUNT(*) FROM (SELECT DISTINCT book, chapter, verse FROM recordings WHERE status = 'accepted')",
    );
    let db_user_recs = app
        .sqlite()
        .query_row(
            "SELECT COUNT(*) FROM recordings WHERE user_id = ?1",
            params![uid],
            |r| r.get::<_, i64>(0),
        )
        .unwrap();

    let (st, _, gstats) = app.json_req(Method::GET, "/api/stats", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(gstats["total_recordings"], db_accepted_total);
    assert_eq!(gstats["recorded_verses"], db_accepted_verses);
    assert_eq!(gstats["total_verses"], 3);
    assert_eq!(gstats["online_users"], 0);

    let (st, _, pstats) = app
        .json_req(Method::GET, "/api/profile/stats", Some(&user_cookie), None)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(pstats["total_recordings"], db_user_recs);
    assert_eq!(pstats["total_listens"], db_total_listens);
    assert_eq!(pstats["unique_listens"], db_unique_listens);

    let (st, _, vstats) = app
        .json_req(
            Method::GET,
            "/api/profile/verses/Genesis/1/2/stats",
            Some(&user_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(vstats["recording_count"], 1);
    assert_eq!(vstats["listen_count"], db_g1v2_listens);
}

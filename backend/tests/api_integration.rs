use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use backend::{
    AppState,
    auth::PasswordConfig,
    bible::{BibleCatalog, VerseEntry},
    build_router,
    db::Db,
    models::{Role, StreamVersePayload},
    stream::VerseStreamHub,
    webm::{MAX_AUDIO_BYTES, build_webm_from_clusters, build_webm_with_duration},
};
use http_body_util::BodyExt;
use proptest::prelude::*;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::Arc;
use tempfile::TempDir;
use tower::ServiceExt;

struct TestApp {
    router: Router,
    state: AppState,
    _dir: TempDir,
}

impl TestApp {
    fn new(bible: BibleCatalog, stream_default_ms: u64) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_in_memory().unwrap();
        let bible = Arc::new(bible);
        let stream = VerseStreamHub::start(db.clone(), Arc::clone(&bible), stream_default_ms);
        let state = AppState {
            db,
            bible,
            stream,
            audio_dir: dir.path().join("audio"),
            password_cfg: PasswordConfig::fast_for_tests(),
            cookie_secure: false,
        };
        let router = build_router(state.clone());
        Self {
            router,
            state,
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
                    text: "In the beginning".into(),
                },
                VerseEntry {
                    book: "Genesis".into(),
                    chapter: 1,
                    verse: 2,
                    text: "The earth was formless".into(),
                },
                VerseEntry {
                    book: "John".into(),
                    chapter: 3,
                    verse: 16,
                    text: "For this is how God loved the world".into(),
                },
            ]),
            stream_default_ms,
        )
    }

    async fn send(&self, req: Request<Body>) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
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
    ) -> (StatusCode, axum::http::HeaderMap, Value) {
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

    async fn register(&self, username: &str, password: &str) -> (String, String) {
        let (status, headers, val) = self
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
        assert_eq!(status, StatusCode::CREATED);
        let set_cookie = headers
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(set_cookie.contains("HttpOnly"));
        let cookie_pair = set_cookie.split(';').next().unwrap().to_string();
        (val["id"].as_str().unwrap().to_string(), cookie_pair)
    }

    async fn register_admin(&self, username: &str, password: &str) -> (String, String) {
        let (id, cookie) = self.register(username, password).await;
        self.state.db.set_user_role(&id, Role::Admin).unwrap();
        (id, cookie)
    }

    async fn upload_recording(
        &self,
        cookie: &str,
        book: &str,
        chapter: u32,
        verse: u32,
        content_type: &str,
        audio_bytes: &[u8],
    ) -> (StatusCode, Value) {
        let boundary = "----TestBoundary7MA4YWxkTrZu0gW";
        let mut body = Vec::new();
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            b"Content-Disposition: form-data; name=\"audio\"; filename=\"clip.webm\"\r\n",
        );
        body.extend_from_slice(format!("Content-Type: {content_type}\r\n\r\n").as_bytes());
        body.extend_from_slice(audio_bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        let uri = format!("/api/verses/{book}/{chapter}/{verse}/recordings");
        let req = Request::builder()
            .method(Method::POST)
            .uri(&uri)
            .header(header::COOKIE, cookie)
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(Body::from(body))
            .unwrap();
        let (status, _, bytes) = self.send(req).await;
        let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, val)
    }
}

#[tokio::test]
async fn auth_and_profile_lifecycle() {
    let app = TestApp::canonical();

    // Unauthenticated /me -> 401
    let (st, _, _) = app.json_req(Method::GET, "/api/auth/me", None, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // Invalid register inputs -> 400 (empty/invalid values) or 422 (missing required fields)
    for bad_payload in [
        json!({ "username": "   ", "password": "pw", "name": "Alice", "gender": "female", "country": "United States" }),
        json!({ "username": "alice", "password": "", "name": "Alice", "gender": "female", "country": "United States" }),
        json!({ "username": "alice", "password": "pw", "name": "   ", "gender": "female", "country": "United States" }),
        json!({ "username": "alice", "password": "pw", "name": "Alice", "gender": "", "country": "United States" }),
        json!({ "username": "alice", "password": "pw", "name": "Alice", "gender": "female", "country": "   " }),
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
    let (st, _, _) = app
        .json_req(
            Method::POST,
            "/api/auth/register",
            None,
            Some(json!({ "username": "alice", "password": "pw" })),
        )
        .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // Register & duplicate -> 409
    let (uid, cookie) = app.register("alice", "secret123").await;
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

    // /me returns full profile
    let (st, _, me) = app
        .json_req(Method::GET, "/api/auth/me", Some(&cookie), None)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        me,
        json!({
            "id": uid,
            "username": "alice",
            "role": "user",
            "name": "alice",
            "gender": "male",
            "country": "United States"
        })
    );
    assert!(me.get("age").is_none());

    // PATCH /api/profile validates gender and merges partial fields
    let (st, _, _) = app
        .json_req(
            Method::PATCH,
            "/api/profile",
            Some(&cookie),
            Some(json!({ "gender": "other" })),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, _, patched) = app
        .json_req(
            Method::PATCH,
            "/api/profile",
            Some(&cookie),
            Some(json!({ "name": "Alice", "gender": "female", "country": "US" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(patched["name"], "Alice");
    assert_eq!(patched["gender"], "female");
    assert_eq!(patched["country"], "US");

    // Partial update preserves untouched fields, null clears specified field
    let (st, _, patched2) = app
        .json_req(
            Method::PATCH,
            "/api/profile",
            Some(&cookie),
            Some(json!({ "name": "Alice B", "country": null })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(patched2["name"], "Alice B");
    assert_eq!(patched2["gender"], "female");
    assert_eq!(patched2["country"], Value::Null);

    // Public profile omits username and role
    let (st, _, pub_prof) = app
        .json_req(Method::GET, &format!("/api/users/{uid}"), None, None)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        pub_prof,
        json!({ "id": uid, "name": "Alice B", "gender": "female", "country": null })
    );
    assert!(pub_prof.get("username").is_none());
    assert!(pub_prof.get("role").is_none());

    // Unknown user -> 404
    let (st, _, _) = app
        .json_req(Method::GET, "/api/users/does-not-exist", None, None)
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Logout -> 204 and clears cookie; old session becomes invalid
    let (st, headers, _) = app
        .json_req(Method::POST, "/api/auth/logout", Some(&cookie), None)
        .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let set_cookie = headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
    assert!(set_cookie.contains("Max-Age=0"));
    assert!(set_cookie.contains("HttpOnly"));

    let (st, _, _) = app
        .json_req(Method::GET, "/api/auth/me", Some(&cookie), None)
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // Login wrong password -> 401; right password -> 200
    let (st, _, _) = app
        .json_req(
            Method::POST,
            "/api/auth/login",
            None,
            Some(json!({ "username": "alice", "password": "wrong" })),
        )
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let (st, headers, login_body) = app
        .json_req(
            Method::POST,
            "/api/auth/login",
            None,
            Some(json!({ "username": "alice", "password": "secret123" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(login_body["username"], "alice");
    assert!(headers.get(header::SET_COOKIE).is_some());
}

#[tokio::test]
async fn verses_books_navigation_and_unrecorded_random() {
    let app = TestApp::canonical();

    let (st, _, books) = app
        .json_req(Method::GET, "/api/verses/books", None, None)
        .await;
    assert_eq!(st, StatusCode::OK);
    let arr = books.as_array().unwrap();
    assert_eq!(arr.len(), 66);
    assert_eq!(arr[0]["book"], "Genesis");
    assert_eq!(arr[0]["chapters"][0], 31);
    assert_eq!(arr[65]["book"], "Revelation");

    let (st, _, verse) = app
        .json_req(Method::GET, "/api/verses/John/3/16", None, None)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(verse["book"], "John");
    assert_eq!(verse["chapter"], 3);
    assert_eq!(verse["verse"], 16);
    assert!(
        verse["text"]
            .as_str()
            .unwrap()
            .contains("For this is how God loved the world")
    );
    assert_eq!(verse["recording_count"], 0);

    // URL-encoded book with space
    let (st, _, sam) = app
        .json_req(Method::GET, "/api/verses/1%20Samuel/1/1", None, None)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sam["book"], "1 Samuel");

    let (st, _, ch) = app
        .json_req(Method::GET, "/api/verses/John/3", None, None)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ch["verses"].as_array().unwrap().len(), 36);

    let (st, _, _) = app
        .json_req(Method::GET, "/api/verses/NotABook/1/1", None, None)
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Test unrecorded/random returns 404 once all verses in a tiny catalog have accepted recordings
    let tiny = TestApp::tiny(500);
    let (_, user_cookie) = tiny.register("rec", "pw").await;
    let (_, admin_cookie) = tiny.register_admin("adm", "pw").await;
    let webm = build_webm_with_duration(1500);

    for (book, ch, v) in [("Genesis", 1, 1), ("Genesis", 1, 2), ("John", 3, 16)] {
        let (st, unrec) = tiny
            .json_req(Method::GET, "/api/verses/unrecorded/random", None, None)
            .await
            .into_200();
        assert_eq!(st, StatusCode::OK);
        assert!(unrec["text"].is_string());

        let (st, created) = tiny
            .upload_recording(&user_cookie, book, ch, v, "audio/webm", &webm)
            .await;
        assert_eq!(st, StatusCode::CREATED);
        let id = created["id"].as_str().unwrap();
        let (st, _, _) = tiny
            .json_req(
                Method::POST,
                &format!("/api/admin/recordings/{id}/accept"),
                Some(&admin_cookie),
                None,
            )
            .await;
        assert_eq!(st, StatusCode::OK);
    }

    let (st, _, _) = tiny
        .json_req(Method::GET, "/api/verses/unrecorded/random", None, None)
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

trait TupleExt {
    fn into_200(self) -> (StatusCode, Value);
}
impl TupleExt for (StatusCode, axum::http::HeaderMap, Value) {
    fn into_200(self) -> (StatusCode, Value) {
        (self.0, self.2)
    }
}

#[tokio::test]
async fn recording_upload_validation_range_streaming_and_deletion() {
    let app = TestApp::canonical();
    let (owner_id, owner_cookie) = app.register("owner", "pw").await;
    let (_, other_cookie) = app.register("other", "pw").await;
    let (_, admin_cookie) = app.register_admin("admin", "pw").await;

    // Wrong media type -> 415
    let valid_webm = build_webm_with_duration(4200);
    let (st, _) = app
        .upload_recording(&owner_cookie, "John", 3, 16, "audio/mpeg", &valid_webm)
        .await;
    assert_eq!(st, StatusCode::UNSUPPORTED_MEDIA_TYPE);

    // Spoofed content-type with garbage bytes -> 400
    let (st, _) = app
        .upload_recording(&owner_cookie, "John", 3, 16, "audio/webm", b"not a webm")
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Duration > 60000 ms -> 400
    let too_long = build_webm_with_duration(60_001);
    let (st, _) = app
        .upload_recording(&owner_cookie, "John", 3, 16, "audio/webm", &too_long)
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Size > 5 MB -> 413
    let mut oversized = build_webm_with_duration(2000);
    oversized.resize(MAX_AUDIO_BYTES + 1, 0);
    let (st, _) = app
        .upload_recording(&owner_cookie, "John", 3, 16, "audio/webm", &oversized)
        .await;
    assert_eq!(st, StatusCode::PAYLOAD_TOO_LARGE);

    // Valid WebM with codecs param -> 201 Created (status: pending)
    let (st, created) = app
        .upload_recording(
            &owner_cookie,
            "John",
            3,
            16,
            "audio/webm; codecs=opus",
            &valid_webm,
        )
        .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(created["user_id"], owner_id);
    assert_eq!(created["duration_ms"], 4200);
    assert_eq!(created["status"], "pending");
    let rec_id = created["id"].as_str().unwrap().to_string();

    // Cluster-only MediaRecorder WebM (unknown sizes, no Info.Duration) -> 201
    let cluster_webm = build_webm_from_clusters(&[(0, vec![0, 500]), (3000, vec![200])], true);
    let (st, created2) = app
        .upload_recording(&owner_cookie, "John", 3, 16, "audio/webm", &cluster_webm)
        .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(created2["duration_ms"], 3200);

    // Audio streaming: full 200 + Accept-Ranges
    let req = Request::builder()
        .method(Method::GET)
        .uri(format!("/api/recordings/{rec_id}/audio"))
        .body(Body::empty())
        .unwrap();
    let (st, headers, bytes) = app.send(req).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(headers.get(header::CONTENT_TYPE).unwrap(), "audio/webm");
    assert_eq!(headers.get(header::ACCEPT_RANGES).unwrap(), "bytes");
    assert_eq!(bytes, valid_webm);

    // Audio Range request -> 206 Partial Content
    let req = Request::builder()
        .method(Method::GET)
        .uri(format!("/api/recordings/{rec_id}/audio"))
        .header(header::RANGE, "bytes=0-11")
        .body(Body::empty())
        .unwrap();
    let (st, headers, bytes) = app.send(req).await;
    assert_eq!(st, StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        headers.get(header::CONTENT_RANGE).unwrap(),
        &format!("bytes 0-11/{}", valid_webm.len())
    );
    assert_eq!(bytes, &valid_webm[0..=11]);

    // Unsatisfiable Range -> 416
    let req = Request::builder()
        .method(Method::GET)
        .uri(format!("/api/recordings/{rec_id}/audio"))
        .header(header::RANGE, "bytes=999999-")
        .body(Body::empty())
        .unwrap();
    let (st, headers, _) = app.send(req).await;
    assert_eq!(st, StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(
        headers.get(header::CONTENT_RANGE).unwrap(),
        &format!("bytes */{}", valid_webm.len())
    );

    // Reject recording -> audio restricted to owner or admin (403 for anon & other user)
    let (st, _, rej) = app
        .json_req(
            Method::POST,
            &format!("/api/admin/recordings/{rec_id}/reject"),
            Some(&admin_cookie),
            Some(json!({ "reason": "background noise" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(rej["status"], "rejected");
    assert_eq!(rej["rejection_reason"], "background noise");

    for (cookie, expected) in [
        (None, StatusCode::FORBIDDEN),
        (Some(other_cookie.as_str()), StatusCode::FORBIDDEN),
        (Some(owner_cookie.as_str()), StatusCode::OK),
        (Some(admin_cookie.as_str()), StatusCode::OK),
    ] {
        let mut b = Request::builder()
            .method(Method::GET)
            .uri(format!("/api/recordings/{rec_id}/audio"));
        if let Some(c) = cookie {
            b = b.header(header::COOKIE, c);
        }
        let (st, _, _) = app.send(b.body(Body::empty()).unwrap()).await;
        assert_eq!(st, expected);
    }

    // Profile recordings shows rejection_reason and filters by status
    let (st, _, prof_recs) = app
        .json_req(
            Method::GET,
            "/api/profile/recordings?status=rejected",
            Some(&owner_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(prof_recs["total"], 1);
    assert_eq!(
        prof_recs["items"][0]["rejection_reason"],
        "background noise"
    );

    // Delete access control: other user -> 403, owner -> 204, gone afterwards
    let (st, _, _) = app
        .json_req(
            Method::DELETE,
            &format!("/api/recordings/{rec_id}"),
            Some(&other_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _, _) = app
        .json_req(
            Method::DELETE,
            &format!("/api/recordings/{rec_id}"),
            Some(&owner_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::NO_CONTENT);

    let req = Request::builder()
        .method(Method::GET)
        .uri(format!("/api/recordings/{rec_id}/audio"))
        .header(header::COOKIE, &owner_cookie)
        .body(Body::empty())
        .unwrap();
    let (st, _, _) = app.send(req).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn feed_feedback_random_recording_and_admin_review() {
    let app = TestApp::canonical();
    let (_, u1_cookie) = app.register("u1", "pw").await;
    let (u2_id, u2_cookie) = app.register("u2", "pw").await;
    let (_, admin_cookie) = app.register_admin("adm", "pw").await;

    // Non-admin blocked from admin endpoints -> 403; unauth -> 401
    let (st, _, _) = app
        .json_req(Method::GET, "/api/admin/recordings", None, None)
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _, _) = app
        .json_req(Method::GET, "/api/admin/recordings", Some(&u1_cookie), None)
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Upload 2 pending recordings on John 3:16
    let webm1 = build_webm_with_duration(1200);
    let webm2 = build_webm_with_duration(2400);
    let (_, r1) = app
        .upload_recording(&u1_cookie, "John", 3, 16, "audio/webm", &webm1)
        .await;
    let (_, r2) = app
        .upload_recording(&u2_cookie, "John", 3, 16, "audio/webm", &webm2)
        .await;
    let id1 = r1["id"].as_str().unwrap().to_string();
    let id2 = r2["id"].as_str().unwrap().to_string();

    // Random accepted recording returns 404 while pending
    let (st, _, _) = app
        .json_req(
            Method::GET,
            "/api/verses/John/3/16/recordings/random",
            None,
            None,
        )
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Feedback: u1 & u2 like id1, u1 dislikes id2 then switches to like then removes vote
    let (st, _, v) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id1}/like"),
            Some(&u1_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        v,
        json!({ "id": id1, "likes": 1, "dislikes": 0, "user_vote": "like" })
    );
    // Duplicate like is idempotent
    let (_, _, v) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id1}/like"),
            Some(&u1_cookie),
            None,
        )
        .await;
    assert_eq!(v["likes"], 1);
    let (_, _, v) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id1}/like"),
            Some(&u2_cookie),
            None,
        )
        .await;
    assert_eq!(v["likes"], 2);

    let (_, _, v) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id2}/dislike"),
            Some(&u1_cookie),
            None,
        )
        .await;
    assert_eq!(
        v,
        json!({ "id": id2, "likes": 0, "dislikes": 1, "user_vote": "dislike" })
    );
    let (_, _, v) = app
        .json_req(
            Method::DELETE,
            &format!("/api/recordings/{id2}/vote"),
            Some(&u1_cookie),
            None,
        )
        .await;
    assert_eq!(
        v,
        json!({ "id": id2, "likes": 0, "dislikes": 0, "user_vote": null })
    );

    // Report id2 with optional JSON omitted (empty body) and with JSON by another user
    let (st, _, rep) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id2}/report"),
            Some(&u1_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(rep, json!({ "id": id2, "reported": true }));
    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id2}/report"),
            Some(&u2_cookie),
            Some(json!({ "reason": "wrong verse" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);

    // Feed shows both pending, sorted by popular puts id1 first, user_vote populated
    let (st, _, feed) = app
        .json_req(
            Method::GET,
            "/api/recordings/feed?sort=popular&limit=10&offset=0",
            Some(&u1_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(feed["total"], 2);
    assert_eq!(feed["items"][0]["id"], id1);
    assert_eq!(feed["items"][0]["likes"], 2);
    assert_eq!(feed["items"][0]["user_vote"], "like");
    assert_eq!(feed["items"][1]["id"], id2);
    assert_eq!(feed["items"][1]["reports"], 2);

    // Feed sorted by random returns all pending items
    let (st, _, random_feed) = app
        .json_req(
            Method::GET,
            "/api/recordings/feed?sort=random&limit=10&offset=0",
            Some(&u1_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(random_feed["total"], 2);
    assert_eq!(random_feed["items"].as_array().unwrap().len(), 2);

    // Admin list recordings filters & sorts
    let (st, _, admin_list) = app
        .json_req(
            Method::GET,
            "/api/admin/recordings?min_likes=2&sort=likes_desc",
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(admin_list["total"], 1);
    assert_eq!(admin_list["items"][0]["id"], id1);

    // Admin reports lists id2 with 2 reports, then dismiss-reports clears them while keeping pending
    let (st, _, reports) = app
        .json_req(Method::GET, "/api/admin/reports", Some(&admin_cookie), None)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(reports["total"], 1);
    assert_eq!(reports["items"][0]["recording_id"], id2);
    assert_eq!(reports["items"][0]["reports"].as_array().unwrap().len(), 2);

    let (st, _, dis) = app
        .json_req(
            Method::POST,
            &format!("/api/admin/recordings/{id2}/dismiss-reports"),
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(dis, json!({ "id": id2, "reports_dismissed": true }));

    let (_, _, reports_after) = app
        .json_req(Method::GET, "/api/admin/reports", Some(&admin_cookie), None)
        .await;
    assert_eq!(reports_after["total"], 0);

    // Accept both recordings -> feed still shows both accepted recordings, verse recording_count == 2, random returns both
    for id in [&id1, &id2] {
        let (st, _, acc) = app
            .json_req(
                Method::POST,
                &format!("/api/admin/recordings/{id}/accept"),
                Some(&admin_cookie),
                None,
            )
            .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(acc["status"], "accepted");
    }

    let (_, _, feed_accepted) = app
        .json_req(Method::GET, "/api/recordings/feed", None, None)
        .await;
    assert_eq!(feed_accepted["total"], 2);

    let (_, _, verse) = app
        .json_req(Method::GET, "/api/verses/John/3/16", None, None)
        .await;
    assert_eq!(verse["recording_count"], 2);

    let mut seen = HashSet::new();
    for _ in 0..30 {
        let (st, _, rand_rec) = app
            .json_req(
                Method::GET,
                "/api/verses/John/3/16/recordings/random",
                Some(&u1_cookie),
                None,
            )
            .await;
        assert_eq!(st, StatusCode::OK);
        let picked = rand_rec["id"].as_str().unwrap().to_string();
        if picked == id1 {
            assert_eq!(rand_rec["user_vote"], "like");
        } else {
            assert_eq!(rand_rec["user_vote"], Value::Null);
            assert_eq!(rand_rec["reader"]["id"], u2_id);
        }
        seen.insert(picked);
        if seen.len() == 2 {
            break;
        }
    }
    assert_eq!(
        seen.len(),
        2,
        "random pick should return multiple distinct recordings"
    );

    // Global stats reflect accepted recordings and unique recorded verses
    let (st, _, stats) = app.json_req(Method::GET, "/api/stats", None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(stats["total_recordings"], 2);
    assert_eq!(stats["recorded_verses"], 1);
    assert_eq!(stats["total_verses"], 31045);
    assert_eq!(stats["online_users"], 0);
}

#[tokio::test]
async fn sse_stream_endpoint_online_users_and_listen_stats() {
    let app = TestApp::tiny(35);
    let (_, cookie) = app.register("streamer", "pw").await;
    let (_, admin_cookie) = app.register_admin("adm", "pw").await;

    // Upload and accept a recording on Genesis 1:2 so stream exercises two-state timing
    let webm = build_webm_with_duration(90);
    let (_, created) = app
        .upload_recording(&cookie, "Genesis", 1, 2, "audio/webm", &webm)
        .await;
    let rec_id = created["id"].as_str().unwrap().to_string();
    app.json_req(
        Method::POST,
        &format!("/api/admin/recordings/{rec_id}/accept"),
        Some(&admin_cookie),
        None,
    )
    .await;

    // Open live SSE stream as authenticated user
    let req = Request::builder()
        .method(Method::GET)
        .uri("/api/verses/stream")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let resp = app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(
        resp.headers()
            .get(header::CONTENT_TYPE)
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("text/event-stream")
    );

    // Online users is 1 while stream is open
    let (_, _, stats_live) = app.json_req(Method::GET, "/api/stats", None, None).await;
    assert_eq!(stats_live["online_users"], 1);

    // Read 4 SSE events (full cycle + wrap-around)
    let mut body = resp.into_body();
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
                        let payload: StreamVersePayload =
                            serde_json::from_str(json_str.trim()).unwrap();
                        events.push(payload);
                    }
                }
            }
        }
    }
    drop(body);

    // Online users drops back to 0 when SSE body is dropped
    let (_, _, stats_after) = app.json_req(Method::GET, "/api/stats", None, None).await;
    assert_eq!(stats_after["online_users"], 0);

    // Verify accepted recording appeared on Genesis 1:2 with duration_ms 90
    let g1v2 = events
        .iter()
        .find(|e| e.book == "Genesis" && e.verse == 2)
        .unwrap();
    assert_eq!(g1v2.duration_ms, 90);
    assert_eq!(g1v2.recording.as_ref().unwrap().id, rec_id);

    // Verify user listen stats and per-verse stats
    let (st, _, pstats) = app
        .json_req(Method::GET, "/api/profile/stats", Some(&cookie), None)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(pstats["total_recordings"], 1);
    assert!(pstats["total_listens"].as_u64().unwrap() >= 4);
    assert_eq!(pstats["unique_listens"], 3);

    let (st, _, vstats) = app
        .json_req(
            Method::GET,
            "/api/profile/verses/Genesis/1/2/stats",
            Some(&cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(vstats["recording_count"], 1);
    assert!(vstats["listen_count"].as_u64().unwrap() >= 1);
}

#[tokio::test]
async fn admin_rbac_empty_reject_admin_delete_and_accepted_feedback() {
    let app = TestApp::canonical();
    let (_, u_cookie) = app.register("user1", "pw").await;
    let (_, admin_cookie) = app.register_admin("admin1", "pw").await;

    let webm = build_webm_with_duration(1800);
    let (_, r1) = app
        .upload_recording(&u_cookie, "Genesis", 1, 1, "audio/webm", &webm)
        .await;
    let id1 = r1["id"].as_str().unwrap().to_string();

    // Every admin endpoint returns 401 when unauthenticated and 403 for regular users
    let admin_routes = [
        (Method::GET, "/api/admin/recordings".to_string()),
        (Method::GET, "/api/admin/reports".to_string()),
        (Method::POST, format!("/api/admin/recordings/{id1}/accept")),
        (Method::POST, format!("/api/admin/recordings/{id1}/reject")),
        (
            Method::POST,
            format!("/api/admin/recordings/{id1}/dismiss-reports"),
        ),
    ];
    for (method, uri) in &admin_routes {
        let (st, _, _) = app.json_req(method.clone(), uri, None, None).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "{method} {uri}");
        let (st, _, _) = app
            .json_req(method.clone(), uri, Some(&u_cookie), None)
            .await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{method} {uri}");
    }

    // Accept id1 and verify feedback works on accepted recordings
    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/admin/recordings/{id1}/accept"),
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let (st, _, liked) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id1}/like"),
            Some(&u_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(liked["likes"], 1);

    // Reject with empty body (no JSON) -> rejection_reason is null, feedback blocked
    let (st, _, rej) = app
        .json_req(
            Method::POST,
            &format!("/api/admin/recordings/{id1}/reject"),
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(rej["rejection_reason"], Value::Null);

    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id1}/dislike"),
            Some(&u_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Admin can delete another user's recording
    let (st, _, _) = app
        .json_req(
            Method::DELETE,
            &format!("/api/recordings/{id1}"),
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn hardening_upload_limit_range_rfc_reports_reject_overflow_and_validation() {
    let app = TestApp::canonical();
    let (_, u_cookie) = app.register("user1", "pw").await;
    let (_, admin_cookie) = app.register_admin("admin1", "pw").await;

    // Upload exceeding DefaultBodyLimit (> 6 MB) still returns 413 Payload Too Large
    let mut huge = build_webm_with_duration(1500);
    huge.resize(MAX_AUDIO_BYTES + 2 * 1024 * 1024, 0);
    let (st, _) = app
        .upload_recording(&u_cookie, "John", 3, 16, "audio/webm", &huge)
        .await;
    assert_eq!(st, StatusCode::PAYLOAD_TOO_LARGE);

    let webm = build_webm_with_duration(2000);
    let (st, created) = app
        .upload_recording(&u_cookie, "John", 3, 16, "audio/webm", &webm)
        .await;
    assert_eq!(st, StatusCode::CREATED);
    let id = created["id"].as_str().unwrap().to_string();

    // Malformed / multi-range Range header is ignored per RFC 9110 §14.2 (200 OK full body)
    let req = Request::builder()
        .method(Method::GET)
        .uri(format!("/api/recordings/{id}/audio"))
        .header(header::RANGE, "bytes=0-3, 4-7")
        .body(Body::empty())
        .unwrap();
    let (st, _, bytes) = app.send(req).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bytes, webm);

    // Case-insensitive BYTES= prefix works
    let req = Request::builder()
        .method(Method::GET)
        .uri(format!("/api/recordings/{id}/audio"))
        .header(header::RANGE, "BYTES=0-5")
        .body(Body::empty())
        .unwrap();
    let (st, _, bytes) = app.send(req).await;
    assert_eq!(st, StatusCode::PARTIAL_CONTENT);
    assert_eq!(bytes, &webm[0..=5]);

    // Oversized report reason rejected with 400
    let long_reason = "x".repeat(1001);
    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id}/report"),
            Some(&u_cookie),
            Some(json!({ "reason": long_reason })),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Report then reject removes recording from /api/admin/reports
    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/recordings/{id}/report"),
            Some(&u_cookie),
            Some(json!({ "reason": "bad audio" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let (_, _, reps_before) = app
        .json_req(Method::GET, "/api/admin/reports", Some(&admin_cookie), None)
        .await;
    assert_eq!(reps_before["total"], 1);

    let (st, _, _) = app
        .json_req(
            Method::POST,
            &format!("/api/admin/recordings/{id}/reject"),
            Some(&admin_cookie),
            Some(json!({ "reason": "confirmed bad" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let (_, _, reps_after) = app
        .json_req(Method::GET, "/api/admin/reports", Some(&admin_cookie), None)
        .await;
    assert_eq!(reps_after["total"], 0);

    // Overflowing u64::MAX offset and min_likes do not wrap negative
    let (st, _, page) = app
        .json_req(
            Method::GET,
            &format!(
                "/api/admin/recordings?status=rejected&min_likes={}&offset={}",
                u64::MAX,
                u64::MAX
            ),
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(page["total"], 0);
    assert!(page["items"].as_array().unwrap().is_empty());

    // Malformed JSON request returns JSON error body
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{invalid"))
        .unwrap();
    let (st, _, body) = app.send(req).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let err_json: Value = serde_json::from_slice(&body).unwrap();
    assert!(err_json["error"].is_string());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn http_audio_range_property(
        start in 0usize..120,
        end in 0usize..120
    ) {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let app = TestApp::tiny(1000);
            let (_, cookie) = app.register("rnguser", "pw").await;
            let webm = build_webm_with_duration(2500);
            let total = webm.len();
            let (st, created) = app
                .upload_recording(&cookie, "Genesis", 1, 1, "audio/webm", &webm)
                .await;
            assert_eq!(st, StatusCode::CREATED);
            let id = created["id"].as_str().unwrap();

            let req = Request::builder()
                .method(Method::GET)
                .uri(format!("/api/recordings/{id}/audio"))
                .header(header::RANGE, format!("bytes={start}-{end}"))
                .body(Body::empty())
                .unwrap();
            let (status, headers, body) = app.send(req).await;
            if start <= end && start < total {
                let clamped_end = end.min(total - 1);
                assert_eq!(status, StatusCode::PARTIAL_CONTENT);
                assert_eq!(
                    headers.get(header::CONTENT_RANGE).unwrap(),
                    &format!("bytes {start}-{clamped_end}/{total}")
                );
                assert_eq!(body, &webm[start..=clamped_end]);
            } else {
                assert_eq!(status, StatusCode::RANGE_NOT_SATISFIABLE);
                assert_eq!(
                    headers.get(header::CONTENT_RANGE).unwrap(),
                    &format!("bytes */{total}")
                );
            }
        });
    }
}

#[tokio::test]
async fn admin_stream_range_rbac_validation_and_live_update() {
    let app = TestApp::tiny(5_000);
    let (_, user_cookie) = app.register("normaluser", "pw").await;
    let (_, admin_cookie) = app.register_admin("admstream", "pw").await;

    // Unauthenticated -> 401
    let (st, _, _) = app
        .json_req(Method::GET, "/api/admin/stream-range", None, None)
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // Non-admin -> 403
    let (st, _, _) = app
        .json_req(
            Method::PUT,
            "/api/admin/stream-range",
            Some(&user_cookie),
            Some(json!({ "mode": "full" })),
        )
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Initial state is full (tiny bible has 2 chapters, 3 verses)
    let (st, _, initial) = app
        .json_req(
            Method::GET,
            "/api/admin/stream-range",
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(initial["mode"], "full");
    assert_eq!(initial["chapter_count"], 4);
    assert_eq!(initial["verse_count"], 3);

    // Validation: missing start/end in range mode
    let (st, _, _) = app
        .json_req(
            Method::PUT,
            "/api/admin/stream-range",
            Some(&admin_cookie),
            Some(json!({ "mode": "range" })),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Validation: invalid chapter reference
    let (st, _, _) = app
        .json_req(
            Method::PUT,
            "/api/admin/stream-range",
            Some(&admin_cookie),
            Some(json!({
                "mode": "range",
                "start": { "book": "Genesis", "chapter": 99 },
                "end": { "book": "John", "chapter": 3 }
            })),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Validation: start after end
    let (st, _, _) = app
        .json_req(
            Method::PUT,
            "/api/admin/stream-range",
            Some(&admin_cookie),
            Some(json!({
                "mode": "range",
                "start": { "book": "John", "chapter": 3 },
                "end": { "book": "Genesis", "chapter": 1 }
            })),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // Open SSE stream before update
    let req = Request::builder()
        .method(Method::GET)
        .uri("/api/verses/stream")
        .body(Body::empty())
        .unwrap();
    let resp = app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let mut body = resp.into_body();
    let mut buf = String::new();

    // Update to single chapter: John 3 (1 chapter, 1 verse in tiny bible)
    let (st, _, updated) = app
        .json_req(
            Method::PUT,
            "/api/admin/stream-range",
            Some(&admin_cookie),
            Some(json!({
                "mode": "range",
                "start": { "book": "john", "chapter": 3 },
                "end": { "book": "john", "chapter": 3 }
            })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(updated["mode"], "range");
    assert_eq!(updated["start"]["book"], "John");
    assert_eq!(updated["start"]["chapter"], 3);
    assert_eq!(updated["end"]["book"], "John");
    assert_eq!(updated["end"]["chapter"], 3);
    assert_eq!(updated["chapter_count"], 1);
    assert_eq!(updated["verse_count"], 1);

    // Verify GET returns the updated range and DB persisted it
    let (st, _, fetched) = app
        .json_req(
            Method::GET,
            "/api/admin/stream-range",
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(fetched, updated);
    assert!(app.state.db.get_stream_range().unwrap().is_some());

    // Verify SSE stream receives initial Genesis 1:1 and then immediately jumps to John 3:16
    let mut seen_verses: Vec<(String, u32, u32)> = Vec::new();
    while seen_verses.len() < 2 {
        let frame = body.frame().await.unwrap().unwrap();
        if let Ok(data) = frame.into_data() {
            buf.push_str(&String::from_utf8_lossy(&data));
            while let Some(pos) = buf.find("\n\n") {
                let chunk = buf[..pos].to_string();
                buf.drain(..pos + 2);
                if let Some(json_str) = chunk.strip_prefix("data: ") {
                    let payload: StreamVersePayload = serde_json::from_str(json_str).unwrap();
                    seen_verses.push((payload.book, payload.chapter, payload.verse));
                }
            }
        }
    }
    assert_eq!(seen_verses[0], ("Genesis".to_string(), 1, 1));
    assert_eq!(seen_verses[1], ("John".to_string(), 3, 16));

    // Restore full Bible mode
    let (st, _, restored) = app
        .json_req(
            Method::PUT,
            "/api/admin/stream-range",
            Some(&admin_cookie),
            Some(json!({ "mode": "full" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(restored["mode"], "full");
    assert_eq!(restored["chapter_count"], 4);
    assert_eq!(restored["verse_count"], 3);
}

#[tokio::test]
async fn cors_allows_configured_origin_with_credentials() {
    let app = TestApp::tiny(1000);
    let router = backend::build_router_with_cors(
        app.state.clone(),
        &["https://frontend.mydomain.com".to_string()],
    );

    let req = Request::builder()
        .method(Method::OPTIONS)
        .uri("/api/stats")
        .header(header::ORIGIN, "https://frontend.mydomain.com")
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
        .body(Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .unwrap(),
        "https://frontend.mydomain.com"
    );
    assert_eq!(
        resp.headers()
            .get(header::ACCESS_CONTROL_ALLOW_CREDENTIALS)
            .unwrap(),
        "true"
    );

    // Unlisted origin does not receive Allow-Origin
    let bad_req = Request::builder()
        .method(Method::GET)
        .uri("/api/stats")
        .header(header::ORIGIN, "https://evil.example.com")
        .body(Body::empty())
        .unwrap();
    let bad_resp = router.oneshot(bad_req).await.unwrap();
    assert!(
        bad_resp
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_none()
    );
}

#[tokio::test]
async fn admin_stream_timing_rbac_validation_and_persistence() {
    let app = TestApp::tiny(1000);

    // Unauthenticated & non-admin -> 401 / 403
    let (st, _, _) = app
        .json_req(Method::GET, "/api/admin/stream-timing", None, None)
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let (_, user_cookie) = app.register("regular", "pw123").await;
    let (st, _, _) = app
        .json_req(
            Method::PUT,
            "/api/admin/stream-timing",
            Some(&user_cookie),
            Some(json!({ "mode": "fixed_seconds", "fixed_seconds": 2, "wpm": 120 })),
        )
        .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (_, admin_cookie) = app.register_admin("boss", "admin123").await;

    // Default timing: wpm=120, fixed_seconds=1, mode="wpm"
    let (st, _, initial) = app
        .json_req(
            Method::GET,
            "/api/admin/stream-timing",
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        initial,
        json!({ "mode": "wpm", "fixed_seconds": 1, "wpm": 120 })
    );

    // Validation rejects 0 or out-of-range values
    for bad in [
        json!({ "mode": "wpm", "fixed_seconds": 0, "wpm": 120 }),
        json!({ "mode": "wpm", "fixed_seconds": 1, "wpm": 0 }),
        json!({ "mode": "wpm", "fixed_seconds": 301, "wpm": 120 }),
        json!({ "mode": "wpm", "fixed_seconds": 1, "wpm": 1001 }),
    ] {
        let (st, _, _) = app
            .json_req(
                Method::PUT,
                "/api/admin/stream-timing",
                Some(&admin_cookie),
                Some(bad),
            )
            .await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
    }

    // Update to fixed_seconds = 3, wpm = 140
    let (st, _, updated) = app
        .json_req(
            Method::PUT,
            "/api/admin/stream-timing",
            Some(&admin_cookie),
            Some(json!({ "mode": "fixed_seconds", "fixed_seconds": 3, "wpm": 140 })),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        updated,
        json!({ "mode": "fixed_seconds", "fixed_seconds": 3, "wpm": 140 })
    );

    // Persisted in SQLite and returned on GET
    let persisted = app.state.db.get_stream_timing().unwrap();
    assert_eq!(persisted.fixed_seconds, 3);
    assert_eq!(persisted.wpm, 140);

    let (st, _, fetched) = app
        .json_req(
            Method::GET,
            "/api/admin/stream-timing",
            Some(&admin_cookie),
            None,
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(fetched, updated);
}

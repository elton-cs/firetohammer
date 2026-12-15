use axum::{
    Json,
    body::{Body, Bytes},
    extract::{Multipart, State, multipart::MultipartError},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use futures_util::Stream;
use std::convert::Infallible;
use std::io::SeekFrom;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use uuid::Uuid;

use crate::AppState;
use crate::auth::{
    AdminUser, AppJson, AppPath, AppQuery, AuthUser, OptionalAuthUser, OptionalJson,
    PasswordConfig, clear_session_cookie_header, extract_session_cookie, generate_session_token,
    session_cookie_header,
};
use crate::bible::{BibleCatalog, BookEntry};
use crate::db::{AdminRecordingFilter, PersistedStreamRange};
use crate::error::AppError;
use crate::models::{
    AcceptRecordingResponse, AdminRecordingItem, AdminRecordingSort, AdminRecordingsQuery,
    AdminReportItem, AuthRequest, AuthResponse, ChapterRef, ChapterResponse, ChapterVerseItem,
    CreateRecordingResponse, DismissReportsResponse, FeedQuery, FeedRecordingItem, FeedSort,
    GlobalStatsResponse, Gender, Paginated, PaginationQuery, ProfileRecordingItem,
    ProfileRecordingsQuery, ProfileStatsResponse, ProfileVerseStatsResponse, PublicUserProfile,
    RandomRecordingResponse, ReasonRequest, RecordingStatus, RegisterRequest,
    RejectRecordingResponse, ReportResponse, Role, StreamRangeMode, StreamRangeResponse,
    StreamTimingConfig, UnrecordedVerseResponse, UpdateProfileRequest, UpdateStreamRangeRequest,
    UserProfileResponse, VerseResponse, VoteKind, VoteResponse, normalize_pagination,
};
use crate::range::{RangeError, parse_byte_range};
use crate::webm::{MAX_AUDIO_BYTES, is_valid_webm_content_type, validate_and_extract_duration_ms};

const AUDIO_STREAM_CHUNK_BYTES: usize = 64 * 1024;

async fn run_blocking<F, T>(f: F) -> Result<T, AppError>
where
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| AppError::Internal(format!("blocking task join: {e}")))?
}

fn map_multipart_error(err: MultipartError, context: &str) -> AppError {
    if err.status() == StatusCode::PAYLOAD_TOO_LARGE {
        AppError::PayloadTooLarge("audio file exceeds maximum size of 5 MB".into())
    } else {
        AppError::BadRequest(format!("{context}: {err}"))
    }
}

fn file_range_stream(
    file: tokio::fs::File,
    remaining: u64,
) -> impl Stream<Item = Result<Bytes, std::io::Error>> + Send + 'static {
    futures_util::stream::try_unfold((file, remaining), |(mut f, rem)| async move {
        if rem == 0 {
            return Ok(None);
        }
        let to_read = (rem as usize).min(AUDIO_STREAM_CHUNK_BYTES);
        let mut buf = vec![0u8; to_read];
        let n = f.read(&mut buf).await?;
        if n == 0 {
            return Ok(None);
        }
        buf.truncate(n);
        Ok(Some((Bytes::from(buf), (f, rem - n as u64))))
    })
}

// Authentication

pub async fn register(
    State(state): State<AppState>,
    AppJson(req): AppJson<RegisterRequest>,
) -> Result<Response, AppError> {
    let username = req.username.trim().to_string();
    let username_chars = username.chars().count();
    if username_chars == 0 || username_chars > 64 {
        return Err(AppError::BadRequest(
            "username must be between 1 and 64 characters".into(),
        ));
    }
    if req.password.is_empty() || req.password.len() > 256 {
        return Err(AppError::BadRequest(
            "password must be between 1 and 256 characters".into(),
        ));
    }
    let name = req.name.trim().to_string();
    let name_chars = name.chars().count();
    if name_chars == 0 || name_chars > 100 {
        return Err(AppError::BadRequest(
            "name must be between 1 and 100 characters".into(),
        ));
    }
    let gender = Gender::parse(req.gender.trim())?;
    let country = req.country.trim().to_string();
    let country_chars = country.chars().count();
    if country_chars == 0 || country_chars > 100 {
        return Err(AppError::BadRequest(
            "country must be between 1 and 100 characters".into(),
        ));
    }

    let password_cfg = state.password_cfg.clone();
    let password = req.password;
    let db = state.db.clone();
    let token = generate_session_token();
    let token_clone = token.clone();
    let user = run_blocking(move || {
        let hash = password_cfg.hash_password(&password)?;
        db.create_user_with_session(
            &username,
            &hash,
            Role::User,
            &name,
            gender,
            &country,
            &token_clone,
        )
    })
    .await?;

    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        session_cookie_header(&token, state.cookie_secure),
    );
    Ok((
        StatusCode::CREATED,
        headers,
        Json(AuthResponse {
            id: user.id,
            username: user.username,
            role: user.role,
        }),
    )
        .into_response())
}

pub async fn login(
    State(state): State<AppState>,
    AppJson(req): AppJson<AuthRequest>,
) -> Result<Response, AppError> {
    let username = req.username.trim().to_string();
    let password = req.password;
    let db = state.db.clone();
    let password_cfg = state.password_cfg.clone();
    let token = generate_session_token();
    let token_clone = token.clone();

    let user = run_blocking(move || {
        let Some(user) = db.find_user_by_username(&username)? else {
            password_cfg.dummy_verify(&password);
            return Err(AppError::Unauthorized(
                "invalid username or password".into(),
            ));
        };
        if !PasswordConfig::verify_password(&password, &user.password_hash) {
            return Err(AppError::Unauthorized(
                "invalid username or password".into(),
            ));
        }
        db.create_session(&token_clone, &user.id)?;
        Ok(user)
    })
    .await?;

    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        session_cookie_header(&token, state.cookie_secure),
    );
    Ok((
        StatusCode::OK,
        headers,
        Json(AuthResponse {
            id: user.id,
            username: user.username,
            role: user.role,
        }),
    )
        .into_response())
}

pub async fn me(AuthUser(user): AuthUser) -> Json<UserProfileResponse> {
    Json(user.to_full_profile())
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    if let Some(token) = extract_session_cookie(&headers) {
        let db = state.db.clone();
        run_blocking(move || db.delete_session(&token)).await?;
    }
    let mut out = HeaderMap::new();
    out.insert(
        header::SET_COOKIE,
        clear_session_cookie_header(state.cookie_secure),
    );
    Ok((StatusCode::NO_CONTENT, out).into_response())
}

// User Profiles

pub async fn update_profile(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppJson(req): AppJson<UpdateProfileRequest>,
) -> Result<Json<UserProfileResponse>, AppError> {
    let patch = req.validate()?;
    let db = state.db.clone();
    let user_id = user.id;
    let updated = run_blocking(move || db.update_profile(&user_id, patch)).await?;
    Ok(Json(updated.to_full_profile()))
}

pub async fn get_user_profile(
    State(state): State<AppState>,
    AppPath(user_id): AppPath<String>,
) -> Result<Json<PublicUserProfile>, AppError> {
    let db = state.db.clone();
    let user = run_blocking(move || db.find_user_by_id(&user_id))
        .await?
        .ok_or_else(|| AppError::NotFound("user not found".into()))?;
    Ok(Json(user.to_public_profile()))
}

pub async fn get_profile_recordings(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppQuery(q): AppQuery<ProfileRecordingsQuery>,
) -> Result<Json<Paginated<ProfileRecordingItem>>, AppError> {
    let status = q
        .status
        .as_deref()
        .map(RecordingStatus::parse)
        .transpose()?;
    let (limit, offset) = normalize_pagination(q.limit, q.offset);
    let db = state.db.clone();
    let bible = Arc::clone(&state.bible);
    let user_id = user.id;
    let page =
        run_blocking(move || db.list_profile_recordings(&user_id, status, limit, offset, &bible))
            .await?;
    Ok(Json(page))
}

// Verses & Streaming

pub async fn stream_verses(
    State(state): State<AppState>,
    OptionalAuthUser(user): OptionalAuthUser,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = state.stream.subscribe_sse(user.map(|u| u.id));
    Sse::new(stream).keep_alive(KeepAlive::default())
}

pub async fn get_books(State(state): State<AppState>) -> Json<Vec<BookEntry>> {
    Json(state.bible.books().to_vec())
}

pub async fn get_verse(
    State(state): State<AppState>,
    AppPath((book, chapter, verse)): AppPath<(String, u32, u32)>,
) -> Result<Json<VerseResponse>, AppError> {
    let entry = state
        .bible
        .get_verse(&book, chapter, verse)
        .ok_or_else(|| AppError::NotFound("verse not found".into()))?
        .clone();
    let db = state.db.clone();
    let book_name = entry.book.clone();
    let ch = entry.chapter;
    let vs = entry.verse;
    let (recording_count, listen_count) = run_blocking(move || {
        let recs = db.count_accepted_recordings_for_verse(&book_name, ch, vs)?;
        let listens = db.count_listens_for_verse(&book_name, ch, vs)?;
        Ok::<_, AppError>((recs, listens))
    })
    .await?;
    Ok(Json(VerseResponse {
        book: entry.book,
        chapter: entry.chapter,
        verse: entry.verse,
        text: entry.text,
        recording_count,
        listen_count,
    }))
}

pub async fn get_chapter(
    State(state): State<AppState>,
    AppPath((book, chapter)): AppPath<(String, u32)>,
) -> Result<Json<ChapterResponse>, AppError> {
    let (canon_book, entries) = state
        .bible
        .get_chapter(&book, chapter)
        .ok_or_else(|| AppError::NotFound("chapter not found".into()))?;
    let canon_owned = canon_book.to_string();
    let entries_owned = entries.to_vec();
    let db = state.db.clone();
    let book_for_db = canon_owned.clone();
    let counts =
        run_blocking(move || db.count_accepted_recordings_for_chapter(&book_for_db, chapter))
            .await?;
    let verses = entries_owned
        .into_iter()
        .map(|e| ChapterVerseItem {
            verse: e.verse,
            text: e.text,
            recording_count: counts.get(&e.verse).copied().unwrap_or(0),
        })
        .collect();
    Ok(Json(ChapterResponse {
        book: canon_owned,
        chapter,
        verses,
    }))
}

pub async fn get_random_unrecorded_verse(
    State(state): State<AppState>,
) -> Result<Json<UnrecordedVerseResponse>, AppError> {
    let db = state.db.clone();
    let bible = Arc::clone(&state.bible);
    let entry = run_blocking(move || Ok(db.random_unrecorded_verse(&bible)?.cloned()))
        .await?
        .ok_or_else(|| AppError::NotFound("all verses have accepted recordings".into()))?;
    Ok(Json(UnrecordedVerseResponse {
        book: entry.book,
        chapter: entry.chapter,
        verse: entry.verse,
        text: entry.text,
    }))
}

// Audio Recordings

pub async fn create_recording(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppPath((book, chapter, verse)): AppPath<(String, u32, u32)>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<CreateRecordingResponse>), AppError> {
    let entry = state
        .bible
        .get_verse(&book, chapter, verse)
        .ok_or_else(|| AppError::NotFound("verse not found".into()))?
        .clone();

    let mut audio_bytes: Option<Vec<u8>> = None;
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| map_multipart_error(e, "invalid multipart body"))?
    {
        if field.name() != Some("audio") {
            continue;
        }
        if !is_valid_webm_content_type(field.content_type()) {
            return Err(AppError::UnsupportedMediaType(
                "only audio/webm content type is accepted".into(),
            ));
        }
        let mut buf = Vec::new();
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|e| map_multipart_error(e, "failed reading audio upload"))?
        {
            if buf.len().saturating_add(chunk.len()) > MAX_AUDIO_BYTES {
                return Err(AppError::PayloadTooLarge(
                    "audio file exceeds maximum size of 5 MB".into(),
                ));
            }
            buf.extend_from_slice(&chunk);
        }
        audio_bytes = Some(buf);
        break;
    }

    let bytes =
        audio_bytes.ok_or_else(|| AppError::BadRequest("missing 'audio' file field".into()))?;
    let (bytes, duration_ms) = run_blocking(move || {
        let dur = validate_and_extract_duration_ms(&bytes)?;
        Ok((bytes, dur))
    })
    .await?;

    let recording_id = Uuid::new_v4().to_string();
    let path = state.audio_path(&recording_id);
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| AppError::Internal(format!("create audio dir: {e}")))?;
    }
    tokio::fs::write(&path, &bytes)
        .await
        .map_err(|e| AppError::Internal(format!("write audio file: {e}")))?;

    let db = state.db.clone();
    let rec_id_for_db = recording_id.clone();
    let user_id = user.id;
    let book_name = entry.book;
    let ch = entry.chapter;
    let vs = entry.verse;
    match run_blocking(move || {
        db.create_recording(&rec_id_for_db, &user_id, &book_name, ch, vs, duration_ms)
    })
    .await
    {
        Ok(created) => Ok((StatusCode::CREATED, Json(created))),
        Err(err) => {
            if let Err(rm_err) = tokio::fs::remove_file(&path).await {
                tracing::warn!(path = %path.display(), error = %rm_err, "failed to clean up audio file");
            }
            Err(err)
        }
    }
}

pub async fn get_random_verse_recording(
    State(state): State<AppState>,
    OptionalAuthUser(user): OptionalAuthUser,
    AppPath((book, chapter, verse)): AppPath<(String, u32, u32)>,
) -> Result<Json<RandomRecordingResponse>, AppError> {
    let entry = state
        .bible
        .get_verse(&book, chapter, verse)
        .ok_or_else(|| AppError::NotFound("verse not found".into()))?
        .clone();
    let db = state.db.clone();
    let viewer_id = user.map(|u| u.id);
    let rec = run_blocking(move || {
        db.random_accepted_recording(
            &entry.book,
            entry.chapter,
            entry.verse,
            viewer_id.as_deref(),
        )
    })
    .await?
    .ok_or_else(|| AppError::NotFound("no accepted recordings for this verse".into()))?;
    Ok(Json(rec))
}

pub async fn get_recordings_feed(
    State(state): State<AppState>,
    OptionalAuthUser(user): OptionalAuthUser,
    AppQuery(q): AppQuery<FeedQuery>,
) -> Result<Json<Paginated<FeedRecordingItem>>, AppError> {
    let sort = FeedSort::parse(q.sort.as_deref())?;
    let (limit, offset) = normalize_pagination(q.limit, q.offset);
    let db = state.db.clone();
    let bible = Arc::clone(&state.bible);
    let viewer_id = user.map(|u| u.id);
    let page = run_blocking(move || {
        db.list_feed_recordings(sort, limit, offset, viewer_id.as_deref(), &bible)
    })
    .await?;
    Ok(Json(page))
}

pub async fn get_recording_audio(
    State(state): State<AppState>,
    OptionalAuthUser(user): OptionalAuthUser,
    AppPath(recording_id): AppPath<String>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let db = state.db.clone();
    let meta = run_blocking(move || db.get_recording_meta(&recording_id))
        .await?
        .ok_or_else(|| AppError::NotFound("recording not found".into()))?;

    if meta.status == RecordingStatus::Rejected {
        let allowed = user
            .as_ref()
            .is_some_and(|u| u.id == meta.user_id || u.role == Role::Admin);
        if !allowed {
            return Err(AppError::Forbidden(
                "rejected recording audio is restricted to owner or admin".into(),
            ));
        }
    }

    let path = state.audio_path(&meta.id);
    let mut file = tokio::fs::File::open(&path).await.map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            AppError::NotFound("audio file not found".into())
        } else {
            AppError::Internal(format!("open audio file: {e}"))
        }
    })?;
    let total_len = file
        .metadata()
        .await
        .map_err(|e| AppError::Internal(format!("stat audio file: {e}")))?
        .len();

    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("audio/webm"));
    resp_headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));

    if let Some(range_val) = headers.get(header::RANGE)
        && let Ok(range_str) = range_val.to_str()
    {
        match parse_byte_range(range_str, total_len) {
            Ok(byte_range) => {
                file.seek(SeekFrom::Start(byte_range.start))
                    .await
                    .map_err(|e| AppError::Internal(format!("seek audio file: {e}")))?;
                let len = byte_range.len();
                resp_headers.insert(
                    header::CONTENT_RANGE,
                    HeaderValue::from_str(&byte_range.content_range_header(total_len))
                        .expect("valid content-range"),
                );
                resp_headers.insert(
                    header::CONTENT_LENGTH,
                    HeaderValue::from_str(&len.to_string()).expect("valid content-length"),
                );
                let body = Body::from_stream(file_range_stream(file, len));
                return Ok((StatusCode::PARTIAL_CONTENT, resp_headers, body).into_response());
            }
            Err(RangeError::Unsatisfiable) => {
                return Err(AppError::RangeNotSatisfiable { total_len });
            }
            // RFC 9110 §14.2: ignore syntactically invalid or unsupported Range headers.
            Err(RangeError::Malformed) => {}
        }
    }

    resp_headers.insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&total_len.to_string()).expect("valid content-length"),
    );
    let body = Body::from_stream(file_range_stream(file, total_len));
    Ok((StatusCode::OK, resp_headers, body).into_response())
}

pub async fn delete_recording(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppPath(recording_id): AppPath<String>,
) -> Result<StatusCode, AppError> {
    let db = state.db.clone();
    let rec_id = recording_id.clone();
    let meta = run_blocking(move || db.get_recording_meta(&rec_id))
        .await?
        .ok_or_else(|| AppError::NotFound("recording not found".into()))?;
    if meta.user_id != user.id && user.role != Role::Admin {
        return Err(AppError::Forbidden(
            "only the recording owner or an admin can delete it".into(),
        ));
    }
    let db = state.db.clone();
    let meta_id = meta.id.clone();
    run_blocking(move || db.delete_recording(&meta_id)).await?;
    let path = state.audio_path(&meta.id);
    if let Err(e) = tokio::fs::remove_file(&path).await
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(path = %path.display(), error = %e, "failed to remove deleted audio file");
    }
    Ok(StatusCode::NO_CONTENT)
}

// Moderation & Feedback

pub async fn like_recording(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppPath(recording_id): AppPath<String>,
) -> Result<Json<VoteResponse>, AppError> {
    let db = state.db.clone();
    let user_id = user.id;
    let res = run_blocking(move || db.set_vote(&recording_id, &user_id, VoteKind::Like)).await?;
    Ok(Json(res))
}

pub async fn dislike_recording(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppPath(recording_id): AppPath<String>,
) -> Result<Json<VoteResponse>, AppError> {
    let db = state.db.clone();
    let user_id = user.id;
    let res = run_blocking(move || db.set_vote(&recording_id, &user_id, VoteKind::Dislike)).await?;
    Ok(Json(res))
}

pub async fn delete_recording_vote(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppPath(recording_id): AppPath<String>,
) -> Result<Json<VoteResponse>, AppError> {
    let db = state.db.clone();
    let user_id = user.id;
    let res = run_blocking(move || db.delete_vote(&recording_id, &user_id)).await?;
    Ok(Json(res))
}

pub async fn report_recording(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppPath(recording_id): AppPath<String>,
    OptionalJson(body): OptionalJson<ReasonRequest>,
) -> Result<Json<ReportResponse>, AppError> {
    let reason = body.map(ReasonRequest::validate).transpose()?.flatten();
    let db = state.db.clone();
    let rec_id = recording_id.clone();
    let user_id = user.id;
    run_blocking(move || db.report_recording(&rec_id, &user_id, reason)).await?;
    Ok(Json(ReportResponse {
        id: recording_id,
        reported: true,
    }))
}

// Admin / Recording Review

pub async fn admin_list_recordings(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
    AppQuery(q): AppQuery<AdminRecordingsQuery>,
) -> Result<Json<Paginated<AdminRecordingItem>>, AppError> {
    let status = match q.status.as_deref() {
        Some(s) => Some(RecordingStatus::parse(s)?),
        None => Some(RecordingStatus::Pending),
    };
    let sort = Some(AdminRecordingSort::parse(q.sort.as_deref())?);
    let (limit, offset) = normalize_pagination(q.limit, q.offset);
    let db = state.db.clone();
    let bible = Arc::clone(&state.bible);
    let filter = AdminRecordingFilter {
        status,
        min_likes: q.min_likes,
        min_dislikes: q.min_dislikes,
        min_reports: q.min_reports,
        sort,
        limit,
        offset,
    };
    let page = run_blocking(move || db.admin_list_recordings(filter, &bible)).await?;
    Ok(Json(page))
}

pub async fn admin_accept_recording(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
    AppPath(recording_id): AppPath<String>,
) -> Result<Json<AcceptRecordingResponse>, AppError> {
    let db = state.db.clone();
    let rec_id = recording_id.clone();
    if !run_blocking(move || db.accept_recording(&rec_id)).await? {
        return Err(AppError::NotFound("recording not found".into()));
    }
    Ok(Json(AcceptRecordingResponse {
        id: recording_id,
        status: RecordingStatus::Accepted,
    }))
}

pub async fn admin_reject_recording(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
    AppPath(recording_id): AppPath<String>,
    OptionalJson(body): OptionalJson<ReasonRequest>,
) -> Result<Json<RejectRecordingResponse>, AppError> {
    let reason = body.map(ReasonRequest::validate).transpose()?.flatten();
    let db = state.db.clone();
    let rec_id = recording_id.clone();
    let reason_for_db = reason.clone();
    if !run_blocking(move || db.reject_recording(&rec_id, reason_for_db.as_deref())).await? {
        return Err(AppError::NotFound("recording not found".into()));
    }
    Ok(Json(RejectRecordingResponse {
        id: recording_id,
        status: RecordingStatus::Rejected,
        rejection_reason: reason,
    }))
}

pub async fn admin_list_reports(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
    AppQuery(q): AppQuery<PaginationQuery>,
) -> Result<Json<Paginated<AdminReportItem>>, AppError> {
    let (limit, offset) = normalize_pagination(q.limit, q.offset);
    let db = state.db.clone();
    let bible = Arc::clone(&state.bible);
    let page = run_blocking(move || db.admin_list_reports(limit, offset, &bible)).await?;
    Ok(Json(page))
}

pub async fn admin_dismiss_reports(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
    AppPath(recording_id): AppPath<String>,
) -> Result<Json<DismissReportsResponse>, AppError> {
    let db = state.db.clone();
    let rec_id = recording_id.clone();
    if !run_blocking(move || db.dismiss_reports(&rec_id)).await? {
        return Err(AppError::NotFound("recording not found".into()));
    }
    Ok(Json(DismissReportsResponse {
        id: recording_id,
        reports_dismissed: true,
    }))
}

fn total_chapters_count(bible: &BibleCatalog) -> usize {
    bible.books().iter().map(|b| b.chapters.len()).sum()
}

fn count_chapters_between(bible: &BibleCatalog, start: &ChapterRef, end: &ChapterRef) -> usize {
    let mut counting = false;
    let mut count = 0;
    for b in bible.books() {
        for ch_idx in 1..=b.chapters.len() as u32 {
            if b.book == start.book && ch_idx == start.chapter {
                counting = true;
            }
            if counting {
                count += 1;
            }
            if b.book == end.book && ch_idx == end.chapter {
                return count;
            }
        }
    }
    count
}

fn stream_range_response_from_bounds(
    bible: &BibleCatalog,
    bounds: Option<(usize, usize)>,
) -> StreamRangeResponse {
    match bounds.filter(|(s, e)| s < e) {
        Some((start_idx, end_excl)) => {
            let start_entry = bible.at_index(start_idx);
            let end_entry = bible.at_index(end_excl - 1);
            match (start_entry, end_entry) {
                (Some(s), Some(e)) => {
                    let start = ChapterRef {
                        book: s.book.clone(),
                        chapter: s.chapter,
                    };
                    let end = ChapterRef {
                        book: e.book.clone(),
                        chapter: e.chapter,
                    };
                    let chapter_count = count_chapters_between(bible, &start, &end);
                    StreamRangeResponse {
                        mode: StreamRangeMode::Range,
                        start: Some(start),
                        end: Some(end),
                        chapter_count,
                        verse_count: end_excl - start_idx,
                    }
                }
                _ => StreamRangeResponse {
                    mode: StreamRangeMode::Full,
                    start: None,
                    end: None,
                    chapter_count: total_chapters_count(bible),
                    verse_count: bible.total_verses(),
                },
            }
        }
        None => StreamRangeResponse {
            mode: StreamRangeMode::Full,
            start: None,
            end: None,
            chapter_count: total_chapters_count(bible),
            verse_count: bible.total_verses(),
        },
    }
}

pub async fn admin_get_stream_range(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
) -> Result<Json<StreamRangeResponse>, AppError> {
    let bounds = state.stream.current_range();
    Ok(Json(stream_range_response_from_bounds(
        &state.bible,
        bounds,
    )))
}

pub async fn admin_set_stream_range(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
    AppJson(body): AppJson<UpdateStreamRangeRequest>,
) -> Result<Json<StreamRangeResponse>, AppError> {
    let (persisted, bounds) = match body.mode {
        StreamRangeMode::Full => (PersistedStreamRange::Full, None),
        StreamRangeMode::Range => {
            let start = body.start.ok_or_else(|| {
                AppError::BadRequest("start and end are required for range mode".into())
            })?;
            let end = body.end.ok_or_else(|| {
                AppError::BadRequest("start and end are required for range mode".into())
            })?;
            let (start_idx, _) = state
                .bible
                .chapter_index_range(&start.book, start.chapter)
                .ok_or_else(|| AppError::BadRequest("invalid start chapter reference".into()))?;
            let (_, end_excl) = state
                .bible
                .chapter_index_range(&end.book, end.chapter)
                .ok_or_else(|| AppError::BadRequest("invalid end chapter reference".into()))?;
            if start_idx >= end_excl {
                return Err(AppError::BadRequest(
                    "start chapter must not come after end chapter".into(),
                ));
            }
            let canon_start_book = state
                .bible
                .canonical_book_name(&start.book)
                .unwrap_or(&start.book)
                .to_string();
            let canon_end_book = state
                .bible
                .canonical_book_name(&end.book)
                .unwrap_or(&end.book)
                .to_string();
            let canon_start = ChapterRef {
                book: canon_start_book,
                chapter: start.chapter,
            };
            let canon_end = ChapterRef {
                book: canon_end_book,
                chapter: end.chapter,
            };
            (
                PersistedStreamRange::Range {
                    start: canon_start,
                    end: canon_end,
                },
                Some((start_idx, end_excl)),
            )
        }
    };

    let db = state.db.clone();
    run_blocking(move || db.set_stream_range(&persisted)).await?;
    state.stream.set_range(bounds);

    Ok(Json(stream_range_response_from_bounds(
        &state.bible,
        bounds,
    )))
}

pub async fn admin_get_stream_timing(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
) -> Result<Json<StreamTimingConfig>, AppError> {
    Ok(Json(state.stream.current_timing()))
}

pub async fn admin_set_stream_timing(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
    AppJson(body): AppJson<StreamTimingConfig>,
) -> Result<Json<StreamTimingConfig>, AppError> {
    let config = body.validate()?;
    let db = state.db.clone();
    run_blocking(move || db.set_stream_timing(&config)).await?;
    state.stream.set_timing(config);
    Ok(Json(config))
}

// Stats

pub async fn get_stats(
    State(state): State<AppState>,
) -> Result<Json<GlobalStatsResponse>, AppError> {
    let db = state.db.clone();
    let (total_recordings, recorded_verses, total_listens) = run_blocking(move || {
        let (recs, verses) = db.global_recording_stats()?;
        let listens = db.global_total_listens()?;
        Ok::<_, AppError>((recs, verses, listens))
    })
    .await?;
    Ok(Json(GlobalStatsResponse {
        total_recordings,
        total_listens,
        recorded_verses,
        total_verses: state.bible.total_verses() as u64,
        online_users: state.stream.online_users(),
    }))
}

pub async fn get_profile_stats(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<ProfileStatsResponse>, AppError> {
    let db = state.db.clone();
    let user_id = user.id;
    let mut stats = run_blocking(move || db.profile_stats(&user_id)).await?;
    stats.total_verses = state.bible.total_verses() as u64;
    Ok(Json(stats))
}

pub async fn get_profile_verse_stats(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    AppPath((book, chapter, verse)): AppPath<(String, u32, u32)>,
) -> Result<Json<ProfileVerseStatsResponse>, AppError> {
    let entry = state
        .bible
        .get_verse(&book, chapter, verse)
        .ok_or_else(|| AppError::NotFound("verse not found".into()))?
        .clone();
    let db = state.db.clone();
    let user_id = user.id;
    let book_name = entry.book.clone();
    let ch = entry.chapter;
    let vs = entry.verse;
    let (recording_count, listen_count) =
        run_blocking(move || db.profile_verse_stats(&user_id, &book_name, ch, vs)).await?;
    Ok(Json(ProfileVerseStatsResponse {
        book: entry.book,
        chapter: entry.chapter,
        verse: entry.verse,
        recording_count,
        listen_count,
    }))
}

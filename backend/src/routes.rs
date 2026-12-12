use axum::{
    Json,
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use futures_util::Stream;
use std::convert::Infallible;
use uuid::Uuid;

use crate::AppState;
use crate::auth::{
    AdminUser, AuthUser, OptionalAuthUser, OptionalJson, PasswordConfig,
    clear_session_cookie_header, extract_session_cookie, generate_session_token,
    session_cookie_header,
};
use crate::bible::BookEntry;
use crate::db::AdminRecordingFilter;
use crate::error::AppError;
use crate::models::{
    AcceptRecordingResponse, AdminRecordingItem, AdminRecordingSort, AdminRecordingsQuery,
    AdminReportItem, AuthRequest, AuthResponse, ChapterResponse, ChapterVerseItem,
    CreateRecordingResponse, DismissReportsResponse, FeedQuery, FeedRecordingItem, FeedSort,
    GlobalStatsResponse, Paginated, PaginationQuery, ProfileRecordingItem, ProfileRecordingsQuery,
    ProfileStatsResponse, ProfileVerseStatsResponse, PublicUserProfile, RandomRecordingResponse,
    ReasonRequest, RecordingStatus, RejectRecordingResponse, ReportResponse, Role,
    UnrecordedVerseResponse, UpdateProfileRequest, UserProfileResponse, VerseResponse, VoteKind,
    VoteResponse, normalize_pagination,
};
use crate::range::parse_byte_range;
use crate::webm::{MAX_AUDIO_BYTES, is_valid_webm_content_type, validate_and_extract_duration_ms};

// Authentication

pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<AuthRequest>,
) -> Result<Response, AppError> {
    let username = req.username.trim();
    if username.is_empty() || username.len() > 64 {
        return Err(AppError::BadRequest(
            "username must be between 1 and 64 characters".into(),
        ));
    }
    if req.password.is_empty() || req.password.len() > 256 {
        return Err(AppError::BadRequest(
            "password must be between 1 and 256 characters".into(),
        ));
    }

    let hash = state.password_cfg.hash_password(&req.password)?;
    let user = state.db.create_user(username, &hash, Role::User)?;
    let token = generate_session_token();
    state.db.create_session(&token, &user.id)?;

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
    Json(req): Json<AuthRequest>,
) -> Result<Response, AppError> {
    let username = req.username.trim();
    let user = state
        .db
        .find_user_by_username(username)?
        .ok_or_else(|| AppError::Unauthorized("invalid username or password".into()))?;
    if !PasswordConfig::verify_password(&req.password, &user.password_hash) {
        return Err(AppError::Unauthorized(
            "invalid username or password".into(),
        ));
    }

    let token = generate_session_token();
    state.db.create_session(&token, &user.id)?;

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
        state.db.delete_session(&token)?;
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
    Json(req): Json<UpdateProfileRequest>,
) -> Result<Json<UserProfileResponse>, AppError> {
    let patch = req.validate()?;
    let updated = state.db.update_profile(&user.id, patch)?;
    Ok(Json(updated.to_full_profile()))
}

pub async fn get_user_profile(
    State(state): State<AppState>,
    Path(user_id): Path<String>,
) -> Result<Json<PublicUserProfile>, AppError> {
    let user = state
        .db
        .find_user_by_id(&user_id)?
        .ok_or_else(|| AppError::NotFound("user not found".into()))?;
    Ok(Json(user.to_public_profile()))
}

pub async fn get_profile_recordings(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Query(q): Query<ProfileRecordingsQuery>,
) -> Result<Json<Paginated<ProfileRecordingItem>>, AppError> {
    let status = q
        .status
        .as_deref()
        .map(RecordingStatus::parse)
        .transpose()?;
    let (limit, offset) = normalize_pagination(q.limit, q.offset);
    let page = state
        .db
        .list_profile_recordings(&user.id, status, limit, offset, &state.bible)?;
    Ok(Json(page))
}

// Verses & Streaming

pub async fn stream_verses(
    State(state): State<AppState>,
    OptionalAuthUser(user): OptionalAuthUser,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = state
        .stream
        .subscribe_sse(state.db.clone(), user.map(|u| u.id));
    Sse::new(stream).keep_alive(KeepAlive::default())
}

pub async fn get_books(State(state): State<AppState>) -> Json<Vec<BookEntry>> {
    Json(state.bible.books().to_vec())
}

pub async fn get_verse(
    State(state): State<AppState>,
    Path((book, chapter, verse)): Path<(String, u32, u32)>,
) -> Result<Json<VerseResponse>, AppError> {
    let entry = state
        .bible
        .get_verse(&book, chapter, verse)
        .ok_or_else(|| AppError::NotFound("verse not found".into()))?;
    let recording_count =
        state
            .db
            .count_accepted_recordings_for_verse(&entry.book, entry.chapter, entry.verse)?;
    Ok(Json(VerseResponse {
        book: entry.book.clone(),
        chapter: entry.chapter,
        verse: entry.verse,
        text: entry.text.clone(),
        recording_count,
    }))
}

pub async fn get_chapter(
    State(state): State<AppState>,
    Path((book, chapter)): Path<(String, u32)>,
) -> Result<Json<ChapterResponse>, AppError> {
    let (canon_book, entries) = state
        .bible
        .get_chapter(&book, chapter)
        .ok_or_else(|| AppError::NotFound("chapter not found".into()))?;
    let counts = state
        .db
        .count_accepted_recordings_for_chapter(canon_book, chapter)?;
    let verses = entries
        .iter()
        .map(|e| ChapterVerseItem {
            verse: e.verse,
            text: e.text.clone(),
            recording_count: counts.get(&e.verse).copied().unwrap_or(0),
        })
        .collect();
    Ok(Json(ChapterResponse {
        book: canon_book.to_string(),
        chapter,
        verses,
    }))
}

pub async fn get_random_unrecorded_verse(
    State(state): State<AppState>,
) -> Result<Json<UnrecordedVerseResponse>, AppError> {
    let entry = state
        .db
        .random_unrecorded_verse(&state.bible)?
        .ok_or_else(|| AppError::NotFound("all verses have accepted recordings".into()))?;
    Ok(Json(UnrecordedVerseResponse {
        book: entry.book.clone(),
        chapter: entry.chapter,
        verse: entry.verse,
        text: entry.text.clone(),
    }))
}

// Audio Recordings

pub async fn create_recording(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((book, chapter, verse)): Path<(String, u32, u32)>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<CreateRecordingResponse>), AppError> {
    let entry = state
        .bible
        .get_verse(&book, chapter, verse)
        .ok_or_else(|| AppError::NotFound("verse not found".into()))?;

    let mut audio_bytes: Option<Vec<u8>> = None;
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("invalid multipart body: {e}")))?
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
            .map_err(|e| AppError::BadRequest(format!("failed reading audio upload: {e}")))?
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
    let duration_ms = validate_and_extract_duration_ms(&bytes)?;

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

    match state.db.create_recording(
        &recording_id,
        &user.id,
        &entry.book,
        entry.chapter,
        entry.verse,
        duration_ms,
    ) {
        Ok(created) => Ok((StatusCode::CREATED, Json(created))),
        Err(err) => {
            let _ = tokio::fs::remove_file(&path).await;
            Err(err)
        }
    }
}

pub async fn get_random_verse_recording(
    State(state): State<AppState>,
    OptionalAuthUser(user): OptionalAuthUser,
    Path((book, chapter, verse)): Path<(String, u32, u32)>,
) -> Result<Json<RandomRecordingResponse>, AppError> {
    let entry = state
        .bible
        .get_verse(&book, chapter, verse)
        .ok_or_else(|| AppError::NotFound("verse not found".into()))?;
    let rec = state
        .db
        .random_accepted_recording(
            &entry.book,
            entry.chapter,
            entry.verse,
            user.as_ref().map(|u| u.id.as_str()),
        )?
        .ok_or_else(|| AppError::NotFound("no accepted recordings for this verse".into()))?;
    Ok(Json(rec))
}

pub async fn get_recordings_feed(
    State(state): State<AppState>,
    OptionalAuthUser(user): OptionalAuthUser,
    Query(q): Query<FeedQuery>,
) -> Result<Json<Paginated<FeedRecordingItem>>, AppError> {
    let sort = FeedSort::parse(q.sort.as_deref())?;
    let (limit, offset) = normalize_pagination(q.limit, q.offset);
    let page = state.db.list_feed_recordings(
        sort,
        limit,
        offset,
        user.as_ref().map(|u| u.id.as_str()),
        &state.bible,
    )?;
    Ok(Json(page))
}

pub async fn get_recording_audio(
    State(state): State<AppState>,
    OptionalAuthUser(user): OptionalAuthUser,
    Path(recording_id): Path<String>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let meta = state
        .db
        .get_recording_meta(&recording_id)?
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
    let data = tokio::fs::read(&path).await.map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            AppError::NotFound("audio file not found".into())
        } else {
            AppError::Internal(format!("read audio file: {e}"))
        }
    })?;
    let total_len = data.len() as u64;

    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("audio/webm"));
    resp_headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));

    if let Some(range_val) = headers.get(header::RANGE) {
        let range_str = range_val
            .to_str()
            .map_err(|_| AppError::RangeNotSatisfiable { total_len })?;
        let byte_range = parse_byte_range(range_str, total_len)
            .map_err(|_| AppError::RangeNotSatisfiable { total_len })?;
        let slice = data[byte_range.start as usize..=byte_range.end as usize].to_vec();
        resp_headers.insert(
            header::CONTENT_RANGE,
            HeaderValue::from_str(&byte_range.content_range_header(total_len))
                .expect("valid content-range"),
        );
        resp_headers.insert(
            header::CONTENT_LENGTH,
            HeaderValue::from_str(&slice.len().to_string()).expect("valid content-length"),
        );
        return Ok((StatusCode::PARTIAL_CONTENT, resp_headers, Body::from(slice)).into_response());
    }

    resp_headers.insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&total_len.to_string()).expect("valid content-length"),
    );
    Ok((StatusCode::OK, resp_headers, Body::from(data)).into_response())
}

pub async fn delete_recording(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(recording_id): Path<String>,
) -> Result<StatusCode, AppError> {
    let meta = state
        .db
        .get_recording_meta(&recording_id)?
        .ok_or_else(|| AppError::NotFound("recording not found".into()))?;
    if meta.user_id != user.id && user.role != Role::Admin {
        return Err(AppError::Forbidden(
            "only the recording owner or an admin can delete it".into(),
        ));
    }
    state.db.delete_recording(&meta.id)?;
    let _ = tokio::fs::remove_file(state.audio_path(&meta.id)).await;
    Ok(StatusCode::NO_CONTENT)
}

// Moderation & Feedback

pub async fn like_recording(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(recording_id): Path<String>,
) -> Result<Json<VoteResponse>, AppError> {
    Ok(Json(state.db.set_vote(
        &recording_id,
        &user.id,
        VoteKind::Like,
    )?))
}

pub async fn dislike_recording(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(recording_id): Path<String>,
) -> Result<Json<VoteResponse>, AppError> {
    Ok(Json(state.db.set_vote(
        &recording_id,
        &user.id,
        VoteKind::Dislike,
    )?))
}

pub async fn delete_recording_vote(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(recording_id): Path<String>,
) -> Result<Json<VoteResponse>, AppError> {
    Ok(Json(state.db.delete_vote(&recording_id, &user.id)?))
}

pub async fn report_recording(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(recording_id): Path<String>,
    OptionalJson(body): OptionalJson<ReasonRequest>,
) -> Result<Json<ReportResponse>, AppError> {
    let reason = body.and_then(|b| b.reason);
    state.db.report_recording(&recording_id, &user.id, reason)?;
    Ok(Json(ReportResponse {
        id: recording_id,
        reported: true,
    }))
}

// Admin / Recording Review

pub async fn admin_list_recordings(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
    Query(q): Query<AdminRecordingsQuery>,
) -> Result<Json<Paginated<AdminRecordingItem>>, AppError> {
    let status = match q.status.as_deref() {
        Some(s) => Some(RecordingStatus::parse(s)?),
        None => Some(RecordingStatus::Pending),
    };
    let sort = Some(AdminRecordingSort::parse(q.sort.as_deref())?);
    let (limit, offset) = normalize_pagination(q.limit, q.offset);
    let page = state.db.admin_list_recordings(
        AdminRecordingFilter {
            status,
            min_likes: q.min_likes,
            min_dislikes: q.min_dislikes,
            min_reports: q.min_reports,
            sort,
            limit,
            offset,
        },
        &state.bible,
    )?;
    Ok(Json(page))
}

pub async fn admin_accept_recording(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
    Path(recording_id): Path<String>,
) -> Result<Json<AcceptRecordingResponse>, AppError> {
    if !state.db.accept_recording(&recording_id)? {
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
    Path(recording_id): Path<String>,
    OptionalJson(body): OptionalJson<ReasonRequest>,
) -> Result<Json<RejectRecordingResponse>, AppError> {
    let reason = body.and_then(|b| b.reason);
    if !state
        .db
        .reject_recording(&recording_id, reason.as_deref())?
    {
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
    Query(q): Query<PaginationQuery>,
) -> Result<Json<Paginated<AdminReportItem>>, AppError> {
    let (limit, offset) = normalize_pagination(q.limit, q.offset);
    let page = state.db.admin_list_reports(limit, offset, &state.bible)?;
    Ok(Json(page))
}

pub async fn admin_dismiss_reports(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
    Path(recording_id): Path<String>,
) -> Result<Json<DismissReportsResponse>, AppError> {
    if !state.db.dismiss_reports(&recording_id)? {
        return Err(AppError::NotFound("recording not found".into()));
    }
    Ok(Json(DismissReportsResponse {
        id: recording_id,
        reports_dismissed: true,
    }))
}

// Stats

pub async fn get_stats(
    State(state): State<AppState>,
) -> Result<Json<GlobalStatsResponse>, AppError> {
    let (total_recordings, recorded_verses) = state.db.global_recording_stats()?;
    Ok(Json(GlobalStatsResponse {
        total_recordings,
        recorded_verses,
        total_verses: state.bible.total_verses() as u64,
        online_users: state.stream.online_users(),
    }))
}

pub async fn get_profile_stats(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<ProfileStatsResponse>, AppError> {
    Ok(Json(state.db.profile_stats(&user.id)?))
}

pub async fn get_profile_verse_stats(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((book, chapter, verse)): Path<(String, u32, u32)>,
) -> Result<Json<ProfileVerseStatsResponse>, AppError> {
    let entry = state
        .bible
        .get_verse(&book, chapter, verse)
        .ok_or_else(|| AppError::NotFound("verse not found".into()))?;
    let (recording_count, listen_count) =
        state
            .db
            .profile_verse_stats(&user.id, &entry.book, entry.chapter, entry.verse)?;
    Ok(Json(ProfileVerseStatsResponse {
        book: entry.book.clone(),
        chapter: entry.chapter,
        verse: entry.verse,
        recording_count,
        listen_count,
    }))
}

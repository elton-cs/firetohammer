pub mod auth;
pub mod bible;
pub mod db;
pub mod error;
pub mod models;
pub mod range;
pub mod routes;
pub mod stream;
pub mod webm;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{delete, get, patch, post},
};
use std::path::PathBuf;
use std::sync::Arc;

use crate::auth::PasswordConfig;
use crate::bible::BibleCatalog;
use crate::db::Db;
use crate::stream::VerseStreamHub;
use crate::webm::MAX_AUDIO_BYTES;

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub bible: Arc<BibleCatalog>,
    pub stream: VerseStreamHub,
    pub audio_dir: PathBuf,
    pub password_cfg: PasswordConfig,
    pub cookie_secure: bool,
}

impl AppState {
    pub fn audio_path(&self, recording_id: &str) -> PathBuf {
        self.audio_dir.join(format!("{recording_id}.webm"))
    }
}

pub fn build_router(state: AppState) -> Router {
    let upload_limit = MAX_AUDIO_BYTES + 1024 * 1024;
    Router::new()
        .route("/api/auth/register", post(routes::register))
        .route("/api/auth/login", post(routes::login))
        .route("/api/auth/me", get(routes::me))
        .route("/api/auth/logout", post(routes::logout))
        .route("/api/profile", patch(routes::update_profile))
        .route("/api/users/{user_id}", get(routes::get_user_profile))
        .route(
            "/api/profile/recordings",
            get(routes::get_profile_recordings),
        )
        .route("/api/verses/stream", get(routes::stream_verses))
        .route("/api/verses/books", get(routes::get_books))
        .route(
            "/api/verses/{book}/{chapter}/{verse}",
            get(routes::get_verse),
        )
        .route("/api/verses/{book}/{chapter}", get(routes::get_chapter))
        .route(
            "/api/verses/unrecorded/random",
            get(routes::get_random_unrecorded_verse),
        )
        .route(
            "/api/verses/{book}/{chapter}/{verse}/recordings",
            post(routes::create_recording).layer(DefaultBodyLimit::max(upload_limit)),
        )
        .route(
            "/api/verses/{book}/{chapter}/{verse}/recordings/random",
            get(routes::get_random_verse_recording),
        )
        .route("/api/recordings/feed", get(routes::get_recordings_feed))
        .route(
            "/api/recordings/{recording_id}/audio",
            get(routes::get_recording_audio),
        )
        .route(
            "/api/recordings/{recording_id}",
            delete(routes::delete_recording),
        )
        .route(
            "/api/recordings/{recording_id}/like",
            post(routes::like_recording),
        )
        .route(
            "/api/recordings/{recording_id}/dislike",
            post(routes::dislike_recording),
        )
        .route(
            "/api/recordings/{recording_id}/vote",
            delete(routes::delete_recording_vote),
        )
        .route(
            "/api/recordings/{recording_id}/report",
            post(routes::report_recording),
        )
        .route("/api/admin/recordings", get(routes::admin_list_recordings))
        .route(
            "/api/admin/recordings/{recording_id}/accept",
            post(routes::admin_accept_recording),
        )
        .route(
            "/api/admin/recordings/{recording_id}/reject",
            post(routes::admin_reject_recording),
        )
        .route("/api/admin/reports", get(routes::admin_list_reports))
        .route(
            "/api/admin/recordings/{recording_id}/dismiss-reports",
            post(routes::admin_dismiss_reports),
        )
        .route(
            "/api/admin/stream-range",
            get(routes::admin_get_stream_range).put(routes::admin_set_stream_range),
        )
        .route("/api/stats", get(routes::get_stats))
        .route("/api/profile/stats", get(routes::get_profile_stats))
        .route(
            "/api/profile/verses/{book}/{chapter}/{verse}/stats",
            get(routes::get_profile_verse_stats),
        )
        .with_state(state)
}

mod routes;

use axum::{
    Router,
    routing::{delete, get, patch, post},
};

#[tokio::main]
async fn main() {
    let app = Router::new()
        // Authentication
        .route("/api/auth/register", post(routes::register))
        .route("/api/auth/login", post(routes::login))
        .route("/api/auth/me", get(routes::me))
        .route("/api/auth/logout", post(routes::logout))
        // User Profiles
        .route("/api/profile", patch(routes::update_profile))
        .route("/api/users/{user_id}", get(routes::get_user_profile))
        .route(
            "/api/profile/recordings",
            get(routes::get_profile_recordings),
        )
        // Verses & Streaming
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
        // Audio Recordings
        .route(
            "/api/verses/{book}/{chapter}/{verse}/recordings",
            post(routes::create_recording),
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
        // Moderation & Feedback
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
        // Admin / Recording Review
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
        // Stats
        .route("/api/stats", get(routes::get_stats))
        .route("/api/profile/stats", get(routes::get_profile_stats))
        .route(
            "/api/profile/verses/{book}/{chapter}/{verse}/stats",
            get(routes::get_profile_verse_stats),
        );

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .expect("failed to bind to 0.0.0.0:3000");
    println!("Listening on {}", listener.local_addr().unwrap());
    axum::serve(listener, app).await.expect("server error");
}

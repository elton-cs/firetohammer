use backend::{
    AppState,
    auth::PasswordConfig,
    bible::BibleCatalog,
    build_router,
    db::Db,
    models::Role,
    stream::{DEFAULT_VERSE_DURATION_MS, VerseStreamHub},
};
use std::path::PathBuf;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".to_string());
    let db_path =
        PathBuf::from(std::env::var("DATABASE_PATH").unwrap_or_else(|_| "data/app.db".to_string()));
    let audio_dir =
        PathBuf::from(std::env::var("AUDIO_DIR").unwrap_or_else(|_| "data/audio".to_string()));
    let bible_path = std::env::var("BIBLE_DATA_PATH").ok().map(PathBuf::from);
    let cookie_secure = matches!(
        std::env::var("COOKIE_SECURE").as_deref(),
        Ok("1") | Ok("true") | Ok("TRUE")
    );

    let bible = Arc::new(
        BibleCatalog::load_or_default(bible_path.as_deref())
            .expect("failed to initialize NLT Bible catalog"),
    );
    let db = Db::open(&db_path).expect("failed to open SQLite database");
    let password_cfg = PasswordConfig::production();

    if let (Ok(admin_user_raw), Ok(admin_pass)) = (
        std::env::var("ADMIN_USERNAME"),
        std::env::var("ADMIN_PASSWORD"),
    ) {
        let admin_user = admin_user_raw.trim();
        assert!(
            !admin_user.is_empty() && !admin_pass.is_empty(),
            "ADMIN_USERNAME and ADMIN_PASSWORD must be non-empty"
        );
        let existing = db
            .find_user_by_username(admin_user)
            .expect("failed to query bootstrap admin user");
        if existing.is_none() {
            let hash = password_cfg
                .hash_password(&admin_pass)
                .expect("failed to hash bootstrap admin password");
            db.create_user(admin_user, &hash, Role::Admin)
                .expect("failed to create bootstrap admin user");
        }
    }

    let stream = VerseStreamHub::start(db.clone(), Arc::clone(&bible), DEFAULT_VERSE_DURATION_MS);
    let state = AppState {
        db,
        bible,
        stream,
        audio_dir,
        password_cfg,
        cookie_secure,
    };

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(&bind_addr)
        .await
        .expect("failed to bind address");
    println!("Listening on {}", listener.local_addr().unwrap());
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server error");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
}

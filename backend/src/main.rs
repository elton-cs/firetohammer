use backend::{
    AppState,
    auth::PasswordConfig,
    bible::BibleCatalog,
    build_router_with_cors,
    db::{Db, PersistedStreamRange},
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
    let cors_origins: Vec<String> = std::env::var("CORS_ORIGIN")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let bible = Arc::new(
        BibleCatalog::load_or_default(bible_path.as_deref())
            .expect("failed to initialize NLT Bible catalog"),
    );
    let cli_stream_range = parse_stream_range_args(&bible);
    let db = Db::open(&db_path).expect("failed to open SQLite database");
    let stream_range = match db
        .get_stream_range()
        .expect("failed to load persisted stream range")
    {
        Some(PersistedStreamRange::Full) => {
            println!("Stream loop using persisted config: Full Bible");
            None
        }
        Some(PersistedStreamRange::Range { start, end }) => {
            if let (Some((s_idx, _)), Some((_, e_excl))) = (
                bible.chapter_index_range(&start.book, start.chapter),
                bible.chapter_index_range(&end.book, end.chapter),
            ) && s_idx < e_excl
            {
                println!(
                    "Stream loop using persisted config: {} {} - {} {} ({} verses)",
                    start.book,
                    start.chapter,
                    end.book,
                    end.chapter,
                    e_excl - s_idx
                );
                Some((s_idx, e_excl))
            } else {
                cli_stream_range
            }
        }
        None => cli_stream_range,
    };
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

    let stream = VerseStreamHub::start_with_range(
        db.clone(),
        Arc::clone(&bible),
        DEFAULT_VERSE_DURATION_MS,
        stream_range,
    );
    let state = AppState {
        db,
        bible,
        stream,
        audio_dir,
        password_cfg,
        cookie_secure,
    };

    let app = build_router_with_cors(state, &cors_origins);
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

fn parse_stream_range_args(bible: &BibleCatalog) -> Option<(usize, usize)> {
    let mut args = std::env::args().skip(1);
    let mut book: Option<String> = None;
    let mut chapter: Option<u32> = None;

    while let Some(arg) = args.next() {
        if arg == "--book" {
            book = Some(args.next().expect("--book requires a value"));
        } else if let Some(val) = arg.strip_prefix("--book=") {
            book = Some(val.to_string());
        } else if arg == "--chap" || arg == "--chapter" {
            let raw = args.next().expect("--chap requires a chapter number");
            chapter = Some(raw.parse().expect("--chap must be a positive integer"));
        } else if let Some(val) = arg
            .strip_prefix("--chap=")
            .or_else(|| arg.strip_prefix("--chapter="))
        {
            chapter = Some(val.parse().expect("--chap must be a positive integer"));
        }
    }

    match (book, chapter) {
        (None, None) => None,
        (Some(b), Some(c)) => {
            let range = bible
                .chapter_index_range(&b, c)
                .unwrap_or_else(|| panic!("chapter not found for --book {b:?} --chap {c}"));
            let canonical = bible.canonical_book_name(&b).unwrap_or(&b);
            println!(
                "Stream loop restricted to {canonical} {c} ({} verses)",
                range.1 - range.0
            );
            Some(range)
        }
        _ => panic!("--book and --chap must be provided together"),
    }
}

use backend::{
    AppState,
    auth::PasswordConfig,
    bible::BibleCatalog,
    build_router_with_cors,
    db::{Db, PersistedStreamRange},
    models::{Gender, PatchField, ProfilePatch, Role},
    stream::VerseStreamHub,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn load_env_file(path: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(contents) = std::fs::read_to_string(path) else {
        return map;
    };
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim_start();
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        if key.is_empty() {
            continue;
        }
        let mut val = v.trim();
        if (val.starts_with('"') && val.ends_with('"') && val.len() >= 2)
            || (val.starts_with('\'') && val.ends_with('\'') && val.len() >= 2)
        {
            val = &val[1..val.len() - 1];
        }
        if !val.is_empty() {
            map.insert(key.to_string(), val.to_string());
        }
    }
    map
}

fn env_var(key: &str, file_env: &HashMap<String, String>) -> Option<String> {
    std::env::var(key)
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| file_env.get(key).cloned())
}

fn load_prod_env() -> HashMap<String, String> {
    let mut candidates = vec![PathBuf::from(".env.prod")];
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join(".env.prod"));
    }

    for path in candidates {
        if path.is_file() {
            println!("Loaded environment from {}", path.display());
            return load_env_file(&path);
        }
    }
    HashMap::new()
}

#[tokio::main]
async fn main() {
    let file_env = load_prod_env();
    let bind_addr = env_var("BIND_ADDR", &file_env).unwrap_or_else(|| "0.0.0.0:3000".to_string());
    let db_path = PathBuf::from(
        env_var("DATABASE_PATH", &file_env).unwrap_or_else(|| "data/app.db".to_string()),
    );
    let audio_dir =
        PathBuf::from(env_var("AUDIO_DIR", &file_env).unwrap_or_else(|| "data/audio".to_string()));
    let bible_path = env_var("BIBLE_DATA_PATH", &file_env).map(PathBuf::from);
    let cookie_secure = matches!(
        env_var("COOKIE_SECURE", &file_env).as_deref(),
        Some("1") | Some("true") | Some("TRUE")
    );
    let cors_origins: Vec<String> = env_var("CORS_ORIGIN", &file_env)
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

    if let (Some(admin_user_raw), Some(admin_pass)) = (
        env_var("ADMIN_USERNAME", &file_env),
        env_var("ADMIN_PASSWORD", &file_env),
    ) {
        let admin_user = admin_user_raw.trim();
        assert!(
            !admin_user.is_empty() && !admin_pass.is_empty(),
            "ADMIN_USERNAME and ADMIN_PASSWORD must be non-empty"
        );
        let existing = db
            .find_user_by_username(admin_user)
            .expect("failed to query bootstrap admin user");
        let admin = match existing {
            Some(user) => user,
            None => {
                let hash = password_cfg
                    .hash_password(&admin_pass)
                    .expect("failed to hash bootstrap admin password");
                db.create_user(admin_user, &hash, Role::Admin)
                    .expect("failed to create bootstrap admin user")
            }
        };
        if admin.name.is_none() || admin.gender.is_none() || admin.country.is_none() {
            db.update_profile(
                &admin.id,
                ProfilePatch {
                    name: if admin.name.is_none() {
                        PatchField::Value("HumbleAdmin".to_string())
                    } else {
                        PatchField::Missing
                    },
                    gender: if admin.gender.is_none() {
                        PatchField::Value(Gender::Male)
                    } else {
                        PatchField::Missing
                    },
                    country: if admin.country.is_none() {
                        PatchField::Value("United States".to_string())
                    } else {
                        PatchField::Missing
                    },
                },
            )
            .expect("failed to set bootstrap admin default profile");
        }
    }

    let stream_timing = db
        .get_stream_timing()
        .expect("failed to load persisted stream timing config");

    let stream = VerseStreamHub::start_with_config(
        db.clone(),
        Arc::clone(&bible),
        stream_range,
        stream_timing,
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

mod db;
mod handlers;

use axum::{
    routing::{get, post, put},
    Router,
};
use db::AppState;
use std::collections::HashMap;
use std::{env, fs};
use tower_http::services::{ServeDir, ServeFile};

/// Reads key=value pairs from `.env` in the working or parent directory.
fn load_dotenv() -> HashMap<String, String> {
    let mut vars = HashMap::new();
    let Some(content) = [".env", "../.env"]
        .iter()
        .find_map(|path| fs::read_to_string(path).ok())
    else {
        return vars;
    };

    for raw_line in content.trim_start_matches('\u{feff}').lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line
            .strip_prefix("export ")
            .map(str::trim_start)
            .unwrap_or(line);
        let Some((raw_key, raw_val)) = line.split_once('=') else {
            continue;
        };
        let key = raw_key.trim();
        if key.is_empty() {
            continue;
        }
        let mut val = raw_val.trim();
        if (val.starts_with('"') && val.ends_with('"') && val.len() >= 2)
            || (val.starts_with('\'') && val.ends_with('\'') && val.len() >= 2)
        {
            val = &val[1..val.len() - 1];
        }
        vars.insert(key.to_string(), val.to_string());
    }
    vars
}

fn get_env(key: &str, dotenv: &HashMap<String, String>) -> Option<String> {
    env::var(key).ok().or_else(|| dotenv.get(key).cloned())
}

#[tokio::main]
async fn main() {
    let dotenv = load_dotenv();
    let database_url = get_env("DATABASE_URL", &dotenv)
        .expect("DATABASE_URL environment variable must be set (or defined in .env)");
    let port = get_env("PORT", &dotenv).unwrap_or_else(|| "3030".to_string());
    let static_dir =
        get_env("STATIC_DIR", &dotenv).unwrap_or_else(|| "../moneynotes/dist".to_string());

    let state = AppState::new(database_url);
    match state.get_client().await {
        Ok(_) => println!("Connected to PostgreSQL database."),
        Err(e) => eprintln!("Warning: Initial PostgreSQL check failed (will retry on requests): {e}"),
    }

    let index_file = format!("{static_dir}/index.html");
    let static_service = ServeDir::new(&static_dir).fallback(ServeFile::new(index_file));

    let app = Router::new()
        .route("/api/health", get(|| async { axum::Json(serde_json::json!({ "status": "ok" })) }))
        .route("/api/now", get(handlers::server_now))
        .route("/api/login", post(handlers::login))
        .route("/api/register", post(handlers::register))
        .route("/api/logout", post(handlers::logout))
        .route("/api/me", get(handlers::me))
        .route("/api/dashboard", get(handlers::get_dashboard))
        .route("/api/keuangan", get(handlers::list_keuangan).post(handlers::create_keuangan))
        .route(
            "/api/keuangan/{id}",
            put(handlers::update_keuangan).delete(handlers::delete_keuangan),
        )
        .route("/api/pinjam", get(handlers::list_pinjam).post(handlers::create_pinjam))
        .route(
            "/api/pinjam/{id}",
            put(handlers::update_pinjam).delete(handlers::delete_pinjam),
        )
        .route("/api/riwayat", get(handlers::list_riwayat))
        .route("/api/users", get(handlers::list_users).post(handlers::create_user))
        .route(
            "/api/users/{id}",
            put(handlers::update_user).delete(handlers::delete_user),
        )
        .with_state(state)
        .fallback_service(static_service);

    let addr = format!("0.0.0.0:{port}");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Failed to bind TCP listener");
    println!("MoneyNotes server listening on http://{addr}");
    axum::serve(listener, app)
        .await
        .expect("Server error");
}

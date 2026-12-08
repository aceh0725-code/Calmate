mod auth;
mod cutout;
mod meals;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use axum::Router;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post, put};
use rusqlite::{Connection, OptionalExtension};
use tower_http::services::{ServeDir, ServeFile};

pub struct Config {
    pub data_dir: PathBuf,
    pub web_dir: PathBuf,
    pub secure_cookie: bool,
}

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

struct Inner {
    db: Mutex<Connection>,
    photos: PathBuf,
    stickers: PathBuf,
    /// u2netp model for the NAS fallback cutout (the PWA ships the same file).
    model: PathBuf,
    /// One cutout at a time keeps the NAS memory peak flat.
    cutting: Mutex<()>,
    secure_cookie: bool,
    web_dir: PathBuf,
}

impl AppState {
    fn db(&self) -> MutexGuard<'_, Connection> {
        self.0.db.lock().unwrap_or_else(|e| e.into_inner())
    }
}

const SCHEMA: &str = "
CREATE TABLE users(
  id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, password_hash TEXT NOT NULL,
  kcal_goal INTEGER NOT NULL, created_at INTEGER NOT NULL,
  friend_id INTEGER REFERENCES users(id) ON DELETE SET NULL);
CREATE TABLE sessions(
  token_hash TEXT PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  expires_at INTEGER NOT NULL);
CREATE TABLE meals(
  id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  day TEXT NOT NULL, meal_type TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'pending',
  board_x REAL NOT NULL DEFAULT 0.5, board_y REAL NOT NULL DEFAULT 0.5,
  board_rot REAL NOT NULL DEFAULT 0, board_scale REAL NOT NULL DEFAULT 1,
  note TEXT NOT NULL DEFAULT '', sticker TEXT /* MIME type of stickers/{id}, NULL until cut out */,
  created_at INTEGER NOT NULL,
  updated_by INTEGER NOT NULL REFERENCES users(id), updated_at INTEGER NOT NULL);
CREATE INDEX meals_user_day ON meals(user_id, day);
CREATE TABLE meal_items(
  id INTEGER PRIMARY KEY, meal_id INTEGER NOT NULL REFERENCES meals(id) ON DELETE CASCADE,
  food_id INTEGER, label TEXT NOT NULL, grams REAL NOT NULL, kcal REAL NOT NULL,
  carb REAL, protein REAL, fat REAL, source TEXT NOT NULL DEFAULT 'user');
CREATE INDEX meal_items_meal ON meal_items(meal_id);
CREATE TABLE reactions(
  id INTEGER PRIMARY KEY, from_user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  to_user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  day TEXT NOT NULL, kind TEXT NOT NULL, created_at INTEGER NOT NULL);
CREATE INDEX reactions_to_day ON reactions(to_user, day);
";

/// Opens (and creates on first run) the data directory and database.
pub fn open(cfg: &Config) -> Result<AppState, Box<dyn std::error::Error>> {
    let photos = cfg.data_dir.join("photos");
    let stickers = cfg.data_dir.join("stickers");
    std::fs::create_dir_all(&photos)?;
    std::fs::create_dir_all(&stickers)?;
    let db = Connection::open(cfg.data_dir.join("calmate.db"))?;
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;")?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version == 0 {
        db.execute_batch(&format!("BEGIN; {SCHEMA} PRAGMA user_version=1; COMMIT;"))?;
    }
    Ok(AppState(Arc::new(Inner {
        db: Mutex::new(db),
        photos,
        stickers,
        model: cfg.web_dir.join("models").join("u2netp.onnx"),
        cutting: Mutex::new(()),
        secure_cookie: cfg.secure_cookie,
        web_dir: cfg.web_dir.clone(),
    })))
}

pub fn add_user(state: &AppState, name: &str, password: &str, kcal_goal: i64) -> Result<(), Box<dyn std::error::Error>> {
    let hash = auth::hash_password(password).map_err(|e| format!("{e:?}"))?;
    state.db().execute(
        "INSERT INTO users(name, password_hash, kcal_goal, created_at) VALUES(?1, ?2, ?3, ?4)",
        (name, hash, kcal_goal, now()),
    )?;
    Ok(())
}

/// Makes `a` and `b` each other's friend. A previous partner of either is unpaired.
pub fn pair(state: &AppState, a: &str, b: &str) -> Result<(), Box<dyn std::error::Error>> {
    if a == b {
        return Err("cannot pair a user with themselves".into());
    }
    let mut db = state.db();
    let tx = db.transaction()?;
    let id = |n: &str| {
        tx.query_row("SELECT id FROM users WHERE name = ?1", [n], |r| r.get::<_, i64>(0))
            .optional()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("no such user: {n}"))
    };
    let (a, b) = (id(a)?, id(b)?);
    tx.execute("UPDATE users SET friend_id = NULL WHERE friend_id IN (?1, ?2)", (a, b))?;
    tx.execute("UPDATE users SET friend_id = ?2 WHERE id = ?1", (a, b))?;
    tx.execute("UPDATE users SET friend_id = ?1 WHERE id = ?2", (a, b))?;
    tx.commit()?;
    Ok(())
}

/// Every user with their friend's name, ordered by name.
pub fn friends(state: &AppState) -> Result<Vec<(String, Option<String>)>, Box<dyn std::error::Error>> {
    let db = state.db();
    let mut q = db.prepare("SELECT u.name, f.name FROM users u LEFT JOIN users f ON f.id = u.friend_id ORDER BY u.name")?;
    let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    Ok(rows)
}

/// `uid` may read and change `owner`'s data: it is their own, or `owner` is their friend.
/// Anything else is reported as not found, so ids of other users' data don't leak.
pub(crate) fn check_access(db: &Connection, uid: i64, owner: i64) -> Result<(), ApiError> {
    if uid == owner {
        return Ok(());
    }
    let friend: Option<i64> = db.query_row("SELECT friend_id FROM users WHERE id = ?1", [uid], |r| r.get(0))?;
    if friend == Some(owner) { Ok(()) } else { Err(ApiError::NotFound) }
}

pub fn router(state: AppState) -> Router {
    let web = state.0.web_dir.clone();
    let api = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/login", post(auth::login))
        .route("/logout", post(auth::logout))
        .route("/me", get(auth::me))
        .route("/users/{id}/goal", put(auth::set_goal))
        .route("/meals", post(meals::create))
        .route("/meals/{id}", patch(meals::update).delete(meals::remove))
        .route("/meals/{id}/photo", get(meals::photo))
        .route("/meals/{id}/sticker", get(meals::sticker))
        .route("/days/{day}", get(meals::day))
        .route("/reactions", post(meals::react))
        .fallback(|| async { ApiError::NotFound })
        .with_state(state);
    Router::new()
        .nest("/api", api)
        .fallback_service(ServeDir::new(&web).precompressed_gzip().fallback(ServeFile::new(web.join("index.html")).precompressed_gzip()))
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

#[derive(Debug)]
pub(crate) enum ApiError {
    BadRequest(&'static str),
    Unauthorized,
    NotFound,
    Internal(String),
}

impl<E: std::error::Error> From<E> for ApiError {
    fn from(e: E) -> Self {
        ApiError::Internal(e.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            ApiError::BadRequest(m) => (StatusCode::BAD_REQUEST, m.to_string()),
            ApiError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized".into()),
            ApiError::NotFound => (StatusCode::NOT_FOUND, "not found".into()),
            ApiError::Internal(m) => {
                eprintln!("internal error: {m}");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())
            }
        };
        (status, axum::Json(serde_json::json!({ "error": msg }))).into_response()
    }
}

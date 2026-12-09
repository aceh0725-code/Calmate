mod ai;
mod auth;
mod body;
mod clip;
mod cutout;
mod events;
mod foods;
mod friends;
mod meals;
mod plan;
mod push;
pub mod worker;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use axum::Router;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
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
    /// VAPID key pair that signs Web Push requests (created on first run).
    vapid: push::Vapid,
    /// Last push per (user, topic), to fold bursts (upload + patch) into one notification.
    pushed: Mutex<HashMap<(i64, &'static str), i64>>,
    /// Reminders already sent: (user, what, local day or fast start).
    reminded: Mutex<std::collections::HashSet<(i64, String)>>,
    /// Live updates: the id of the user whose diary changed.
    events: tokio::sync::broadcast::Sender<i64>,
    /// Wakes the AI worker's long-poll when a meal needs recognising.
    jobs: tokio::sync::Notify,
    /// Secret the laptop worker sends (`data_dir/worker.token`).
    worker_token: String,
    /// Unix time of the laptop worker's last request.
    worker_seen: std::sync::atomic::AtomicI64,
    /// Private recognition files (`data_dir/ai/`, see `clip.rs`).
    ai_dir: PathBuf,
}

impl AppState {
    fn db(&self) -> MutexGuard<'_, Connection> {
        self.0.db.lock().unwrap_or_else(|e| e.into_inner())
    }
}

const SCHEMA: &str = "
CREATE TABLE users(
  id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE /* login id */, password_hash TEXT NOT NULL,
  kcal_goal INTEGER NOT NULL, created_at INTEGER NOT NULL,
  nickname TEXT NOT NULL, code TEXT NOT NULL /* friend invite code */);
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
  carb REAL, protein REAL, fat REAL, source TEXT NOT NULL DEFAULT 'user',
  fiber REAL, sugar REAL, sodium REAL /* mg */);
CREATE INDEX meal_items_meal ON meal_items(meal_id);
CREATE TABLE reactions(
  id INTEGER PRIMARY KEY, from_user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  to_user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  day TEXT NOT NULL, kind TEXT NOT NULL, created_at INTEGER NOT NULL);
CREATE INDEX reactions_to_day ON reactions(to_user, day);
";

/// Friends, friend requests and push subscriptions (schema version 2).
const FRIENDS: &str = "
CREATE UNIQUE INDEX users_code ON users(code);
CREATE TABLE friends(
  a INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  b INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at INTEGER NOT NULL, PRIMARY KEY(a, b), CHECK(a < b)) WITHOUT ROWID;
CREATE INDEX friends_b ON friends(b);
CREATE TABLE friend_requests(
  id INTEGER PRIMARY KEY, from_user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  to_user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  created_at INTEGER NOT NULL, UNIQUE(from_user, to_user));
CREATE INDEX friend_requests_to ON friend_requests(to_user);
CREATE TABLE push_subs(
  endpoint TEXT PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  p256dh TEXT NOT NULL, auth TEXT NOT NULL, lang TEXT NOT NULL, created_at INTEGER NOT NULL);
CREATE INDEX push_subs_user ON push_subs(user_id);
";

/// Water and weight per day (schema version 4).
const BODY: &str = "
CREATE TABLE body_logs(
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, day TEXT NOT NULL,
  water_ml INTEGER NOT NULL DEFAULT 0, weight REAL, PRIMARY KEY(user_id, day)) WITHOUT ROWID;
";

/// Exercise log and per-user plan settings (schema version 5).
const PLAN: &str = "
CREATE TABLE exercises(
  id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  day TEXT NOT NULL, kind TEXT NOT NULL, minutes INTEGER NOT NULL, kcal REAL NOT NULL, created_at INTEGER NOT NULL);
CREATE INDEX exercises_user_day ON exercises(user_id, day);
ALTER TABLE users ADD COLUMN weight_goal REAL;
ALTER TABLE users ADD COLUMN fast_start INTEGER /* unix time, NULL when not fasting */;
ALTER TABLE users ADD COLUMN fast_hours INTEGER NOT NULL DEFAULT 16;
ALTER TABLE users ADD COLUMN remind INTEGER NOT NULL DEFAULT 0 /* meal reminders on */;
ALTER TABLE users ADD COLUMN tz INTEGER NOT NULL DEFAULT 540 /* minutes east of UTC */;
";

/// Opens (and creates on first run) the data directory and database.
pub fn open(cfg: &Config) -> Result<AppState, Box<dyn std::error::Error>> {
    let photos = cfg.data_dir.join("photos");
    let stickers = cfg.data_dir.join("stickers");
    std::fs::create_dir_all(&photos)?;
    std::fs::create_dir_all(&stickers)?;
    let mut db = Connection::open(cfg.data_dir.join("calmate.db"))?;
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;")?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version == 0 {
        db.execute_batch(&format!("BEGIN; {SCHEMA} {FRIENDS} {} {BODY} {PLAN} {} PRAGMA user_version=6; COMMIT;", foods::SCHEMA, ai::SCHEMA))?;
    }
    let version = if version == 0 { 6 } else { version };
    if version == 1 {
        migrate_v1(&mut db)?;
    }
    if (1..=2).contains(&version) {
        db.execute_batch(&format!("BEGIN; {} PRAGMA user_version=3; COMMIT;", foods::SCHEMA))?;
    }
    if (1..=3).contains(&version) {
        // The food table is rebuilt from the embedded data with fiber, sugar and sodium.
        db.execute_batch(&format!(
            "BEGIN; DROP TABLE foods; {} ALTER TABLE meal_items ADD COLUMN fiber REAL;
             ALTER TABLE meal_items ADD COLUMN sugar REAL; ALTER TABLE meal_items ADD COLUMN sodium REAL;
             {BODY} PRAGMA user_version=4; COMMIT;",
            foods::SCHEMA
        ))?;
    }
    if (1..=4).contains(&version) {
        db.execute_batch(&format!("BEGIN; {PLAN} PRAGMA user_version=5; COMMIT;"))?;
    }
    if (1..=5).contains(&version) {
        db.execute_batch(&format!("BEGIN; {} PRAGMA user_version=6; COMMIT;", ai::SCHEMA))?;
    }
    if version <= 6 {
        db.execute_batch(&format!("BEGIN; {} PRAGMA user_version=7; COMMIT;", ai::TIPS))?;
    }
    foods::load_if_empty(&mut db)?;
    ai::seed_aliases(&mut db)?;
    let ai_dir = cfg.data_dir.join("ai");
    ai::load_extra(&mut db, &ai_dir)?;
    Ok(AppState(Arc::new(Inner {
        db: Mutex::new(db),
        photos,
        stickers,
        model: cfg.web_dir.join("models").join("u2netp.onnx"),
        cutting: Mutex::new(()),
        secure_cookie: cfg.secure_cookie,
        web_dir: cfg.web_dir.clone(),
        vapid: push::Vapid::load_or_create(&cfg.data_dir.join("vapid.key"))?,
        pushed: Mutex::new(HashMap::new()),
        reminded: Mutex::new(Default::default()),
        events: tokio::sync::broadcast::channel(16).0,
        jobs: tokio::sync::Notify::new(),
        worker_token: ai::load_or_create_token(&cfg.data_dir.join("worker.token"))?,
        worker_seen: Default::default(),
        ai_dir,
    })))
}

/// The trial release (v1) had one friend per user (`users.friend_id`) and no
/// nickname or invite code. The old column stays but is no longer read.
fn migrate_v1(db: &mut Connection) -> Result<(), Box<dyn std::error::Error>> {
    let tx = db.transaction()?;
    tx.execute_batch("ALTER TABLE users ADD COLUMN nickname TEXT NOT NULL DEFAULT ''; UPDATE users SET nickname = name;
                      ALTER TABLE users ADD COLUMN code TEXT NOT NULL DEFAULT '';")?;
    let ids = tx.prepare("SELECT id FROM users")?.query_map([], |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()?;
    for id in ids {
        tx.execute("UPDATE users SET code = ?1 WHERE id = ?2", (friends::new_code(), id))?;
    }
    tx.execute_batch(FRIENDS)?;
    tx.execute("INSERT INTO friends(a, b, created_at) SELECT id, friend_id, ?1 FROM users WHERE friend_id > id", [now()])?;
    tx.execute_batch("UPDATE users SET friend_id = NULL; PRAGMA user_version=2;")?;
    tx.commit()?;
    Ok(())
}

/// Login ids: 3-20 lowercase letters, digits or `_` (typed on phone keyboards in any language).
pub(crate) fn valid_login(name: &str) -> bool {
    (3..=20).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Creates a user (NAS command; the app has its own sign-up). The nickname starts as the login id.
pub fn add_user(state: &AppState, name: &str, password: &str, kcal_goal: i64) -> Result<(), Box<dyn std::error::Error>> {
    if !valid_login(name) {
        return Err("login id must be 3-20 of a-z, 0-9, _".into());
    }
    if password.len() < 8 {
        return Err("password must be at least 8 characters".into());
    }
    let hash = auth::hash_password(password).map_err(|e| format!("{e:?}"))?;
    friends::insert_user(&state.db(), name, name, &hash, kcal_goal).map_err(|e| format!("{e:?}"))?;
    Ok(())
}

/// Resets a forgotten password (NAS command) and signs the user out everywhere.
pub fn set_password(state: &AppState, name: &str, password: &str) -> Result<(), Box<dyn std::error::Error>> {
    if password.len() < 8 {
        return Err("password must be at least 8 characters".into());
    }
    let hash = auth::hash_password(password).map_err(|e| format!("{e:?}"))?;
    let db = state.db();
    let uid: i64 = db
        .query_row("SELECT id FROM users WHERE name = ?1", [name], |r| r.get(0))
        .optional()?
        .ok_or_else(|| format!("no such user: {name}"))?;
    db.execute("UPDATE users SET password_hash = ?1 WHERE id = ?2", (hash, uid))?;
    db.execute("DELETE FROM sessions WHERE user_id = ?1", [uid])?;
    Ok(())
}

/// The secret to give the laptop worker (`calmate worker`).
pub fn worker_token(state: &AppState) -> &str {
    &state.0.worker_token
}

/// Every user as (login id, nickname, friends' login ids), ordered by login id.
pub fn users(state: &AppState) -> Result<Vec<(String, String, Vec<String>)>, Box<dyn std::error::Error>> {
    let db = state.db();
    let mut q = db.prepare("SELECT id, name, nickname FROM users ORDER BY name")?;
    let mut fq = db.prepare(
        "SELECT u.name FROM friends f JOIN users u ON u.id = CASE WHEN f.a = ?1 THEN f.b ELSE f.a END
         WHERE f.a = ?1 OR f.b = ?1 ORDER BY u.name",
    )?;
    let rows = q.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<Vec<_>, _>>()?;
    let mut out = Vec::new();
    for (id, name, nick) in rows {
        out.push((name, nick, fq.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?));
    }
    Ok(out)
}

/// `uid` may read and change `owner`'s data: it is their own, or `owner` is their friend.
/// Anything else is reported as not found, so ids of other users' data don't leak.
pub(crate) fn check_access(db: &Connection, uid: i64, owner: i64) -> Result<(), ApiError> {
    if uid == owner {
        return Ok(());
    }
    if friends::are_friends(db, uid, owner)? { Ok(()) } else { Err(ApiError::NotFound) }
}

pub use plan::{reminders, spawn_reminders};

pub fn router(state: AppState) -> Router {
    let web = state.0.web_dir.clone();
    let api = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/version", get(|| async { env!("CARGO_PKG_VERSION") }))
        .route("/events", get(events::stream))
        .route("/signup", post(auth::signup))
        .route("/login", post(auth::login))
        .route("/logout", post(auth::logout))
        .route("/me", get(auth::me))
        .route("/users/{id}/goal", put(auth::set_goal))
        .route("/meals", post(meals::create))
        .route("/meals/{id}", patch(meals::update).delete(meals::remove))
        .route("/meals/{id}/photo", get(meals::photo))
        .route("/meals/{id}/copy", post(meals::copy))
        .route("/meals/{id}/sticker", get(meals::sticker))
        .route("/days/{day}", get(meals::day))
        .route("/reactions", post(meals::react))
        .route("/body/{day}", put(body::set))
        .route("/history", get(body::history))
        .route("/weights", get(body::weights))
        .route("/exercises", post(plan::add_exercise))
        .route("/exercises/{id}", delete(plan::drop_exercise))
        .route("/me/settings", put(plan::settings))
        .route("/foods", get(foods::search))
        .route("/foods/mine", get(foods::mine))
        .route("/foods/suggest", get(foods::suggest))
        .route("/friends/requests", post(friends::request))
        .route("/friends/requests/{id}", delete(friends::drop_request))
        .route("/friends/requests/{id}/accept", post(friends::accept))
        .route("/friends/{id}", delete(friends::unfriend))
        .route("/push/key", get(push::key))
        .route("/push/subscribe", post(push::subscribe))
        .route("/push/unsubscribe", post(push::unsubscribe))
        .route("/worker/next", get(ai::next))
        .route("/worker/photo/{id}", get(ai::photo))
        .route("/worker/result", post(ai::result))
        .route("/worker/tip", get(ai::tip_next).post(ai::tip))
        .route("/ai/dishes", get(ai::dishes))
        .route("/ai/files/{name}", get(ai::file))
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
    /// The request clashes with what exists: login id taken, already friends, already asked.
    Conflict(&'static str),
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
            ApiError::Conflict(m) => (StatusCode::CONFLICT, m.to_string()),
            ApiError::NotFound => (StatusCode::NOT_FOUND, "not found".into()),
            ApiError::Internal(m) => {
                eprintln!("internal error: {m}");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())
            }
        };
        (status, axum::Json(serde_json::json!({ "error": msg }))).into_response()
    }
}

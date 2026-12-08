use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::{FromRequestParts, Path, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{AppendHeaders, IntoResponse};
use axum::Json;
use rusqlite::OptionalExtension;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{ApiError, AppState, check_access, friends, now, valid_login};

const SESSION_SECS: i64 = 180 * 24 * 3600;

pub(crate) fn hash_password(pw: &str) -> Result<String, ApiError> {
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|e| ApiError::Internal(e.to_string()))?;
    let salt = SaltString::encode_b64(&salt).map_err(|e| ApiError::Internal(e.to_string()))?;
    Argon2::default()
        .hash_password(pw.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| ApiError::Internal(e.to_string()))
}

fn token_hash(token: &str) -> String {
    Sha256::digest(token.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn sid(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|kv| kv.trim().strip_prefix("sid="))
}

/// The signed-in user, taken from the `sid` cookie.
pub(crate) struct User(pub i64);

impl FromRequestParts<AppState> for User {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let token = sid(&parts.headers).ok_or(ApiError::Unauthorized)?;
        let id = state
            .db()
            .query_row(
                "SELECT user_id FROM sessions WHERE token_hash = ?1 AND expires_at > ?2",
                (token_hash(token), now()),
                |r| r.get(0),
            )
            .optional()?;
        id.map(User).ok_or(ApiError::Unauthorized)
    }
}

#[derive(Deserialize)]
pub(crate) struct Login {
    name: String,
    password: String,
}

pub(crate) async fn login(State(st): State<AppState>, Json(l): Json<Login>) -> Result<impl IntoResponse, ApiError> {
    let row: Option<(i64, String)> = st
        .db()
        .query_row("SELECT id, password_hash FROM users WHERE name = ?1", [&l.name], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let (uid, hash) = row.ok_or(ApiError::Unauthorized)?;
    // Argon2 takes tens of ms: keep it off the async workers.
    let ok = tokio::task::spawn_blocking(move || {
        PasswordHash::new(&hash).is_ok_and(|h| Argon2::default().verify_password(l.password.as_bytes(), &h).is_ok())
    })
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    if !ok {
        return Err(ApiError::Unauthorized);
    }
    Ok((AppendHeaders([(header::SET_COOKIE, new_session(&st, uid)?)]), Json(json!({ "ok": true }))))
}

/// Starts a session for `uid` and returns its `Set-Cookie` value.
fn new_session(st: &AppState, uid: i64) -> Result<String, ApiError> {
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(|e| ApiError::Internal(e.to_string()))?;
    let token: String = raw.iter().map(|b| format!("{b:02x}")).collect();
    let t = now();
    {
        let db = st.db();
        db.execute("DELETE FROM sessions WHERE expires_at <= ?1", [t])?;
        db.execute(
            "INSERT INTO sessions(token_hash, user_id, expires_at) VALUES(?1, ?2, ?3)",
            (token_hash(&token), uid, t + SESSION_SECS),
        )?;
    }
    let secure = if st.0.secure_cookie { "; Secure" } else { "" };
    Ok(format!("sid={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={SESSION_SECS}{secure}"))
}

#[derive(Deserialize)]
pub(crate) struct Signup {
    name: String,
    nickname: String,
    password: String,
}

/// Open sign-up: the server is only reachable inside the tailnet, and a new
/// account sees nothing but its own diary until someone accepts it as a friend.
/// Forgotten passwords are reset by the admin on the NAS (`calmate passwd`).
pub(crate) async fn signup(State(st): State<AppState>, Json(s): Json<Signup>) -> Result<impl IntoResponse, ApiError> {
    let nickname = s.nickname.trim();
    if !valid_login(&s.name) || !(1..=20).contains(&nickname.chars().count()) || s.password.len() < 8 {
        return Err(ApiError::BadRequest("login id 3-20 of a-z 0-9 _, nickname 1-20 characters, password 8+"));
    }
    let password = s.password;
    let hash = tokio::task::spawn_blocking(move || hash_password(&password)).await.map_err(|e| ApiError::Internal(e.to_string()))??;
    let uid = friends::insert_user(&st.db(), &s.name, nickname, &hash, 1800)?;
    Ok((StatusCode::CREATED, AppendHeaders([(header::SET_COOKIE, new_session(&st, uid)?)]), Json(json!({ "ok": true }))))
}

pub(crate) async fn logout(State(st): State<AppState>, headers: HeaderMap) -> Result<impl IntoResponse, ApiError> {
    if let Some(t) = sid(&headers) {
        st.db().execute("DELETE FROM sessions WHERE token_hash = ?1", [token_hash(t)])?;
    }
    Ok((
        StatusCode::NO_CONTENT,
        AppendHeaders([(header::SET_COOKIE, "sid=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0")]),
    ))
}

pub(crate) async fn me(State(st): State<AppState>, User(uid): User) -> Result<Json<Value>, ApiError> {
    let db = st.db();
    let mut v = db.query_row("SELECT name, nickname, kcal_goal, code, weight_goal, fast_start, fast_hours, remind FROM users WHERE id = ?1", [uid], |r| {
        Ok(json!({
            "id": uid, "name": r.get::<_, String>(0)?, "nickname": r.get::<_, String>(1)?,
            "kcal_goal": r.get::<_, i64>(2)?, "code": r.get::<_, String>(3)?,
            "weight_goal": r.get::<_, Option<f64>>(4)?, "fast_start": r.get::<_, Option<i64>>(5)?,
            "fast_hours": r.get::<_, i64>(6)?, "remind": r.get::<_, bool>(7)?,
        }))
    })?;
    for (k, x) in friends::summary(&db, uid)?.as_object().into_iter().flatten() {
        v[k] = x.clone();
    }
    Ok(Json(v))
}

#[derive(Deserialize)]
pub(crate) struct Goal {
    kcal_goal: i64,
}

/// Sets the daily goal of the caller or their friend.
pub(crate) async fn set_goal(
    State(st): State<AppState>,
    User(uid): User,
    Path(owner): Path<i64>,
    Json(g): Json<Goal>,
) -> Result<StatusCode, ApiError> {
    let db = st.db();
    check_access(&db, uid, owner)?;
    if !(1..=10_000).contains(&g.kcal_goal) {
        return Err(ApiError::BadRequest("kcal_goal must be 1..=10000"));
    }
    db.execute("UPDATE users SET kcal_goal = ?1 WHERE id = ?2", (g.kcal_goal, owner))?;
    Ok(StatusCode::NO_CONTENT)
}

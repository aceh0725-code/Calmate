//! Friends: everyone has an invite code; entering someone's code sends them a
//! request, and they accept or decline it. Friends can do everything in each
//! other's diary (see `check_access`).

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::User;
use crate::push::{self, Note};
use crate::{ApiError, AppState, now};

/// No 0/O, 1/I/L: codes are read aloud and typed by hand.
const CODE_CHARS: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

pub(crate) fn new_code() -> String {
    let mut raw = [0u8; 6];
    getrandom::fill(&mut raw).expect("OS random source");
    raw.iter().map(|b| CODE_CHARS[*b as usize % CODE_CHARS.len()] as char).collect()
}

/// Inserts a user with a fresh invite code and returns its id.
pub(crate) fn insert_user(db: &Connection, name: &str, nickname: &str, hash: &str, kcal_goal: i64) -> Result<i64, ApiError> {
    let taken: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM users WHERE name = ?1)", [name], |r| r.get(0))?;
    if taken {
        return Err(ApiError::Conflict("login id taken"));
    }
    // A code clash is astronomically rare; a few tries settle it.
    for _ in 0..5 {
        let r = db.execute(
            "INSERT INTO users(name, nickname, password_hash, kcal_goal, created_at, code) VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
            (name, nickname, hash, kcal_goal, now(), new_code()),
        );
        match r {
            Ok(_) => return Ok(db.last_insert_rowid()),
            Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::ConstraintViolation => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(ApiError::Internal("no free invite code".into()))
}

/// Friend pairs are stored once, smaller id first.
fn pair(a: i64, b: i64) -> (i64, i64) {
    (a.min(b), a.max(b))
}

pub(crate) fn are_friends(db: &Connection, a: i64, b: i64) -> rusqlite::Result<bool> {
    db.query_row("SELECT EXISTS(SELECT 1 FROM friends WHERE a = ?1 AND b = ?2)", pair(a, b), |r| r.get(0))
}

pub(crate) fn nickname(db: &Connection, uid: i64) -> rusqlite::Result<String> {
    db.query_row("SELECT nickname FROM users WHERE id = ?1", [uid], |r| r.get(0))
}

/// `/api/me` part: friends and pending requests both ways.
pub(crate) fn summary(db: &Connection, uid: i64) -> Result<Value, ApiError> {
    let friends = db
        .prepare(
            "SELECT u.id, u.nickname, u.kcal_goal FROM friends f JOIN users u ON u.id = CASE WHEN f.a = ?1 THEN f.b ELSE f.a END
             WHERE f.a = ?1 OR f.b = ?1 ORDER BY f.created_at, u.id",
        )?
        .query_map([uid], |r| Ok(json!({ "id": r.get::<_, i64>(0)?, "nickname": r.get::<_, String>(1)?, "kcal_goal": r.get::<_, i64>(2)? })))?
        .collect::<Result<Vec<_>, _>>()?;
    let requests = |sql: &str| -> Result<Vec<Value>, ApiError> {
        Ok(db
            .prepare(sql)?
            .query_map([uid], |r| Ok(json!({ "id": r.get::<_, i64>(0)?, "user": { "id": r.get::<_, i64>(1)?, "nickname": r.get::<_, String>(2)? } })))?
            .collect::<Result<Vec<_>, _>>()?)
    };
    let incoming = requests("SELECT q.id, u.id, u.nickname FROM friend_requests q JOIN users u ON u.id = q.from_user WHERE q.to_user = ?1 ORDER BY q.id DESC")?;
    let outgoing = requests("SELECT q.id, u.id, u.nickname FROM friend_requests q JOIN users u ON u.id = q.to_user WHERE q.from_user = ?1 ORDER BY q.id DESC")?;
    Ok(json!({ "friends": friends, "incoming": incoming, "outgoing": outgoing }))
}

fn befriend(db: &Connection, a: i64, b: i64) -> rusqlite::Result<()> {
    let (x, y) = pair(a, b);
    db.execute("INSERT OR IGNORE INTO friends(a, b, created_at) VALUES(?1, ?2, ?3)", (x, y, now()))?;
    db.execute("DELETE FROM friend_requests WHERE (from_user = ?1 AND to_user = ?2) OR (from_user = ?2 AND to_user = ?1)", (a, b))?;
    Ok(())
}

#[derive(Deserialize)]
pub(crate) struct Request {
    code: String,
}

/// Sends a request to the owner of `code`. If they already asked us, we just become friends.
pub(crate) async fn request(State(st): State<AppState>, User(uid): User, Json(r): Json<Request>) -> Result<(StatusCode, Json<Value>), ApiError> {
    let code = r.code.trim().to_ascii_uppercase();
    let (to, me, accepted) = {
        let db = st.db();
        let to: i64 = db
            .query_row("SELECT id FROM users WHERE code = ?1", [&code], |r| r.get(0))
            .optional()?
            .ok_or(ApiError::NotFound)?;
        if to == uid {
            return Err(ApiError::BadRequest("that is your own code"));
        }
        if are_friends(&db, uid, to)? {
            return Err(ApiError::Conflict("already friends"));
        }
        let theirs: bool =
            db.query_row("SELECT EXISTS(SELECT 1 FROM friend_requests WHERE from_user = ?1 AND to_user = ?2)", (to, uid), |r| r.get(0))?;
        if theirs {
            befriend(&db, uid, to)?;
        } else if db.execute(
            "INSERT OR IGNORE INTO friend_requests(from_user, to_user, created_at) VALUES(?1, ?2, ?3)",
            (uid, to, now()),
        )? == 0
        {
            return Err(ApiError::Conflict("already asked"));
        }
        (to, nickname(&db, uid)?, theirs)
    };
    if accepted {
        push::notify(&st, to, Note::Accepted { by: &me });
        Ok((StatusCode::OK, Json(json!({ "status": "friends" }))))
    } else {
        push::notify(&st, to, Note::Request { from: &me });
        Ok((StatusCode::CREATED, Json(json!({ "status": "sent" }))))
    }
}

/// The receiver accepts a request.
pub(crate) async fn accept(State(st): State<AppState>, User(uid): User, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    let (from, me) = {
        let db = st.db();
        let from: i64 = db
            .query_row("SELECT from_user FROM friend_requests WHERE id = ?1 AND to_user = ?2", (id, uid), |r| r.get(0))
            .optional()?
            .ok_or(ApiError::NotFound)?;
        befriend(&db, uid, from)?;
        (from, nickname(&db, uid)?)
    };
    push::notify(&st, from, Note::Accepted { by: &me });
    Ok(StatusCode::NO_CONTENT)
}

/// The receiver declines, or the sender cancels.
pub(crate) async fn drop_request(State(st): State<AppState>, User(uid): User, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    let n = st.db().execute("DELETE FROM friend_requests WHERE id = ?1 AND (from_user = ?2 OR to_user = ?2)", (id, uid))?;
    if n == 0 { Err(ApiError::NotFound) } else { Ok(StatusCode::NO_CONTENT) }
}

/// Either side ends the friendship. Each keeps their own diary.
pub(crate) async fn unfriend(State(st): State<AppState>, User(uid): User, Path(other): Path<i64>) -> Result<StatusCode, ApiError> {
    let n = st.db().execute("DELETE FROM friends WHERE a = ?1 AND b = ?2", pair(uid, other))?;
    if n == 0 { Err(ApiError::NotFound) } else { Ok(StatusCode::NO_CONTENT) }
}

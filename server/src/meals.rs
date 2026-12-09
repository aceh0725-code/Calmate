use axum::Json;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::auth::User;
use crate::push::{self, Note};
use crate::{ApiError, AppState, ai, check_access, cutout, events, friends, now};

const MEAL_TYPES: [&str; 4] = ["breakfast", "lunch", "dinner", "snack"];

/// `YYYY-MM-DD` with a plausible month and day.
pub(crate) fn valid_day(d: &str) -> bool {
    let b = d.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |s: &str| s.parse::<u32>().ok();
    matches!((num(&d[0..4]), num(&d[5..7]), num(&d[8..10])), (Some(_), Some(m), Some(dd)) if (1..=12).contains(&m) && (1..=31).contains(&dd))
}

fn is_jpeg(b: &[u8]) -> bool {
    b.starts_with(&[0xFF, 0xD8, 0xFF])
}

/// MIME type of a sticker the phone made: WebP, or PNG from iOS Safari (no WebP encoder).
fn sticker_type(b: &[u8]) -> Option<&'static str> {
    if b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else {
        None
    }
}

/// NAS fallback: cut the sticker out here when the phone could not.
fn cut_on_nas(st: AppState, id: i64, jpeg: axum::body::Bytes) {
    tokio::task::spawn_blocking(move || {
        let _one_at_a_time = st.0.cutting.lock().unwrap_or_else(|e| e.into_inner());
        let webp = match cutout::make_sticker(&jpeg, &st.0.model) {
            Ok(Some(w)) => w,
            Ok(None) => return, // nothing found: the photo itself is shown
            Err(e) => return eprintln!("cutout meal {id}: {e}"),
        };
        let path = st.0.stickers.join(id.to_string());
        if let Err(e) = std::fs::write(&path, webp) {
            return eprintln!("cutout meal {id}: {e}");
        }
        let n = st.db().execute("UPDATE meals SET sticker = 'image/webp' WHERE id = ?1", [id]).unwrap_or(0);
        if n == 0 {
            let _ = std::fs::remove_file(path); // meal was deleted meanwhile
        }
    });
}

pub(crate) async fn create(State(st): State<AppState>, User(uid): User, mut mp: Multipart) -> Result<impl IntoResponse, ApiError> {
    let (mut day, mut meal_type, mut photo, mut sticker, mut owner) = (None, None, None, None, uid);
    while let Some(f) = mp.next_field().await.map_err(|_| ApiError::BadRequest("bad multipart"))? {
        match f.name() {
            Some("day") => day = Some(f.text().await.map_err(|_| ApiError::BadRequest("bad day"))?),
            Some("meal_type") => meal_type = Some(f.text().await.map_err(|_| ApiError::BadRequest("bad meal_type"))?),
            Some("user") => {
                let v = f.text().await.map_err(|_| ApiError::BadRequest("bad user"))?;
                owner = v.parse().map_err(|_| ApiError::BadRequest("user must be a user id"))?;
            }
            Some("sticker") => sticker = Some(f.bytes().await.map_err(|_| ApiError::BadRequest("sticker too large"))?),
            Some("photo") => photo = Some(f.bytes().await.map_err(|_| ApiError::BadRequest("photo too large"))?),
            _ => {}
        }
    }
    let day = day.filter(|d| valid_day(d)).ok_or(ApiError::BadRequest("day must be YYYY-MM-DD"))?;
    let meal_type = meal_type
        .filter(|m| MEAL_TYPES.contains(&m.as_str()))
        .ok_or(ApiError::BadRequest("meal_type must be breakfast|lunch|dinner|snack"))?;
    let photo = photo.filter(|p| is_jpeg(p)).ok_or(ApiError::BadRequest("photo must be a JPEG"))?;
    let sticker = match sticker {
        Some(s) => Some((sticker_type(&s).ok_or(ApiError::BadRequest("sticker must be WebP or PNG"))?, s)),
        None => None,
    };

    let id = {
        let db = st.db();
        check_access(&db, uid, owner)?;
        let t = now();
        db.execute(
            "INSERT INTO meals(user_id, day, meal_type, created_at, updated_by, updated_at) VALUES(?1, ?2, ?3, ?4, ?5, ?4)",
            (owner, &day, &meal_type, t, uid),
        )?;
        db.last_insert_rowid()
    };
    if let Err(e) = tokio::fs::write(st.0.photos.join(format!("{id}.jpg")), &photo).await {
        st.db().execute("DELETE FROM meals WHERE id = ?1", [id])?;
        return Err(e.into());
    }
    match sticker {
        Some((mime, s)) => {
            tokio::fs::write(st.0.stickers.join(id.to_string()), &s).await?;
            st.db().execute("UPDATE meals SET sticker = ?1 WHERE id = ?2", (mime, id))?;
        }
        None => cut_on_nas(st.clone(), id, photo),
    }
    ai::wake_after_settle(&st);
    meal_changed(&st, uid, owner);
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "day": day, "meal_type": meal_type, "status": "pending" }))))
}

#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Status {
    Pending,
    Review,
    Confirmed,
}

#[derive(Deserialize)]
struct Board {
    x: f64,
    y: f64,
    rot: f64,
    scale: f64,
}

#[derive(Deserialize)]
struct Item {
    label: String,
    grams: f64,
    kcal: f64,
    food_id: Option<i64>,
    carb: Option<f64>,
    protein: Option<f64>,
    fat: Option<f64>,
    fiber: Option<f64>,
    sugar: Option<f64>,
    sodium: Option<f64>,
    /// The AI's name for this line, sent back unchanged so a correction can be learned.
    ai_name: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct Patch {
    status: Option<Status>,
    meal_type: Option<String>,
    note: Option<String>,
    board: Option<Board>,
    items: Option<Vec<Item>>,
}

/// The meal exists and belongs to `uid` or their friend; returns its owner.
fn can_touch(db: &rusqlite::Connection, id: i64, uid: i64) -> Result<i64, ApiError> {
    let owner = db
        .query_row("SELECT user_id FROM meals WHERE id = ?1", [id], |r| r.get(0))
        .optional()?
        .ok_or(ApiError::NotFound)?;
    check_access(db, uid, owner)?;
    Ok(owner)
}

/// Updates open apps, and tells the owner when a friend changed their diary.
fn meal_changed(st: &AppState, by: i64, owner: i64) {
    events::changed(st, owner);
    if by == owner {
        return;
    }
    let nick = friends::nickname(&st.db(), by); // lock released before notify
    if let Ok(nick) = nick {
        push::notify(st, owner, Note::Meal { by: &nick });
    }
}

pub(crate) async fn update(
    State(st): State<AppState>,
    User(uid): User,
    Path(id): Path<i64>,
    Json(p): Json<Patch>,
) -> Result<Json<Value>, ApiError> {
    if p.meal_type.as_deref().is_some_and(|m| !MEAL_TYPES.contains(&m)) {
        return Err(ApiError::BadRequest("meal_type must be breakfast|lunch|dinner|snack"));
    }
    let mut db = st.db();
    let owner = can_touch(&db, id, uid)?;
    let tx = db.transaction()?;
    tx.execute("UPDATE meals SET updated_by = ?1, updated_at = ?2 WHERE id = ?3", (uid, now(), id))?;
    if let Some(s) = p.status {
        let s = serde_json::to_value(s)?;
        tx.execute("UPDATE meals SET status = ?1 WHERE id = ?2", (s.as_str(), id))?;
    }
    if let Some(m) = &p.meal_type {
        tx.execute("UPDATE meals SET meal_type = ?1 WHERE id = ?2", (m, id))?;
    }
    if let Some(n) = &p.note {
        tx.execute("UPDATE meals SET note = ?1 WHERE id = ?2", (n, id))?;
    }
    if let Some(b) = &p.board {
        tx.execute(
            "UPDATE meals SET board_x = ?1, board_y = ?2, board_rot = ?3, board_scale = ?4 WHERE id = ?5",
            (b.x, b.y, b.rot, b.scale, id),
        )?;
    }
    if let Some(items) = &p.items {
        tx.execute("DELETE FROM meal_items WHERE meal_id = ?1", [id])?;
        // The user has taken over: the AI won't fill this meal, even if emptied.
        tx.execute("UPDATE meals SET ai_tries = ?1 WHERE id = ?2", (ai::TRIES, id))?;
        // The tip was about the old lines: the laptop writes a new one.
        tx.execute("UPDATE meals SET tip = NULL, tip_tries = 0 WHERE id = ?1", [id])?;
        let mut ins = tx.prepare(
            "INSERT INTO meal_items(meal_id, food_id, label, grams, kcal, carb, protein, fat, fiber, sugar, sodium, ai_name)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        )?;
        for i in items {
            ins.execute(rusqlite::params![id, i.food_id, &i.label, i.grams, i.kcal, i.carb, i.protein, i.fat, i.fiber, i.sugar, i.sodium, i.ai_name])?;
            if let (Some(name), Some(food)) = (&i.ai_name, i.food_id) {
                ai::learn(&tx, name, food)?;
            }
        }
    }
    tx.commit()?;
    drop(db);
    meal_changed(&st, uid, owner);
    Ok(Json(json!({ "ok": true })))
}

pub(crate) async fn remove(State(st): State<AppState>, User(uid): User, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    let owner = {
        let db = st.db();
        let owner = can_touch(&db, id, uid)?;
        db.execute("DELETE FROM meals WHERE id = ?1", [id])?;
        owner
    };
    meal_changed(&st, uid, owner);
    for f in [st.0.photos.join(format!("{id}.jpg")), st.0.stickers.join(id.to_string())] {
        match tokio::fs::remove_file(f).await {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Eats the same again (nosh long-press "copy"): a new meal on the same day with the
/// same photo, sticker, items and note, placed a little beside the original.
pub(crate) async fn copy(State(st): State<AppState>, User(uid): User, Path(id): Path<i64>) -> Result<impl IntoResponse, ApiError> {
    let (new_id, owner, sticker) = {
        let mut db = st.db();
        let owner = can_touch(&db, id, uid)?;
        let tx = db.transaction()?;
        let t = now();
        tx.execute(
            "INSERT INTO meals(user_id, day, meal_type, status, board_x, board_y, board_rot, board_scale, note, sticker, created_at, updated_by, updated_at)
             SELECT user_id, day, meal_type, status, min(board_x + 0.08, 0.95), board_y, board_rot, board_scale, note, sticker, ?1, ?2, ?1
             FROM meals WHERE id = ?3",
            (t, uid, id),
        )?;
        let new_id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO meal_items(meal_id, food_id, label, grams, kcal, carb, protein, fat, source, fiber, sugar, sodium, ai_name)
             SELECT ?1, food_id, label, grams, kcal, carb, protein, fat, source, fiber, sugar, sodium, ai_name FROM meal_items WHERE meal_id = ?2 ORDER BY id",
            (new_id, id),
        )?;
        let sticker: Option<String> = tx.query_row("SELECT sticker FROM meals WHERE id = ?1", [new_id], |r| r.get(0))?;
        tx.commit()?;
        (new_id, owner, sticker.is_some())
    };
    let mut files = vec![(st.0.photos.join(format!("{id}.jpg")), st.0.photos.join(format!("{new_id}.jpg")))];
    if sticker {
        files.push((st.0.stickers.join(id.to_string()), st.0.stickers.join(new_id.to_string())));
    }
    for (from, to) in files {
        if let Err(e) = tokio::fs::copy(&from, &to).await {
            st.db().execute("DELETE FROM meals WHERE id = ?1", [new_id])?;
            return Err(e.into());
        }
    }
    meal_changed(&st, uid, owner);
    Ok((StatusCode::CREATED, Json(json!({ "id": new_id }))))
}

pub(crate) async fn photo(State(st): State<AppState>, User(uid): User, Path(id): Path<i64>) -> Result<impl IntoResponse, ApiError> {
    can_touch(&st.db(), id, uid)?;
    let bytes = tokio::fs::read(st.0.photos.join(format!("{id}.jpg"))).await.map_err(|_| ApiError::NotFound)?;
    Ok(([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "private, max-age=31536000, immutable")], bytes))
}

pub(crate) async fn sticker(State(st): State<AppState>, User(uid): User, Path(id): Path<i64>) -> Result<impl IntoResponse, ApiError> {
    let mime: Option<String> = {
        let db = st.db();
        can_touch(&db, id, uid)?;
        db.query_row("SELECT sticker FROM meals WHERE id = ?1", [id], |r| r.get(0))?
    };
    let mime = mime.ok_or(ApiError::NotFound)?;
    let bytes = tokio::fs::read(st.0.stickers.join(id.to_string())).await.map_err(|_| ApiError::NotFound)?;
    Ok(([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "private, max-age=31536000, immutable".into())], bytes))
}

/// Friend reactions (CalJimi style). `poke` nudges a friend who hasn't logged yet.
const REACTIONS: [&str; 6] = ["cheer", "brag", "hungry", "date", "over", "poke"];

#[derive(Deserialize)]
pub(crate) struct Reaction {
    to: i64,
    day: String,
    kind: String,
}

pub(crate) async fn react(State(st): State<AppState>, User(uid): User, Json(r): Json<Reaction>) -> Result<StatusCode, ApiError> {
    if !valid_day(&r.day) || !REACTIONS.contains(&r.kind.as_str()) {
        return Err(ApiError::BadRequest("day must be YYYY-MM-DD and kind one of cheer|brag|hungry|date|over|poke"));
    }
    if r.to == uid {
        return Err(ApiError::BadRequest("reactions go to a friend"));
    }
    let nick = {
        let db = st.db();
        check_access(&db, uid, r.to)?;
        db.execute(
            "INSERT INTO reactions(from_user, to_user, day, kind, created_at) VALUES(?1, ?2, ?3, ?4, ?5)",
            (uid, r.to, &r.day, &r.kind, now()),
        )?;
        friends::nickname(&db, uid)?
    };
    events::changed(&st, r.to);
    push::notify(&st, r.to, Note::Reaction { from: &nick, kind: &r.kind });
    Ok(StatusCode::CREATED)
}

#[derive(Deserialize)]
pub(crate) struct DayQuery {
    /// Whose day to show; defaults to the caller.
    user: Option<i64>,
}

pub(crate) async fn day(
    State(st): State<AppState>,
    User(uid): User,
    Path(day): Path<String>,
    Query(q): Query<DayQuery>,
) -> Result<Json<Value>, ApiError> {
    if !valid_day(&day) {
        return Err(ApiError::BadRequest("day must be YYYY-MM-DD"));
    }
    let owner = q.user.unwrap_or(uid);
    let db = st.db();
    check_access(&db, uid, owner)?;
    let mut meals_q = db.prepare(
        "SELECT id, meal_type, status, board_x, board_y, board_rot, board_scale, note, created_at, updated_by, sticker IS NOT NULL, tip
         FROM meals WHERE user_id = ?1 AND day = ?2 ORDER BY created_at, id",
    )?;
    let mut items_q = db.prepare(
        "SELECT food_id, label, grams, kcal, carb, protein, fat, source, fiber, sugar, sodium, ai_name FROM meal_items WHERE meal_id = ?1 ORDER BY id",
    )?;
    let mut total = 0.0;
    let mut meals = Vec::new();
    let rows = meals_q.query_map((owner, &day), |r| {
        Ok((
            r.get::<_, i64>(0)?,
            json!({
                "meal_type": r.get::<_, String>(1)?,
                "status": r.get::<_, String>(2)?,
                "board": { "x": r.get::<_, f64>(3)?, "y": r.get::<_, f64>(4)?, "rot": r.get::<_, f64>(5)?, "scale": r.get::<_, f64>(6)? },
                "note": r.get::<_, String>(7)?,
                "created_at": r.get::<_, i64>(8)?,
                "updated_by": r.get::<_, i64>(9)?,
                "sticker": r.get::<_, bool>(10)?,
                "tip": r.get::<_, Option<String>>(11)?.and_then(|t| serde_json::from_str::<Value>(&t).ok()),
            }),
        ))
    })?;
    for row in rows {
        let (id, mut m) = row?;
        let items = items_q
            .query_map([id], |r| {
                Ok(json!({
                    "food_id": r.get::<_, Option<i64>>(0)?, "label": r.get::<_, String>(1)?,
                    "grams": r.get::<_, f64>(2)?, "kcal": r.get::<_, f64>(3)?,
                    "carb": r.get::<_, Option<f64>>(4)?, "protein": r.get::<_, Option<f64>>(5)?,
                    "fat": r.get::<_, Option<f64>>(6)?, "source": r.get::<_, String>(7)?,
                    "fiber": r.get::<_, Option<f64>>(8)?, "sugar": r.get::<_, Option<f64>>(9)?,
                    "sodium": r.get::<_, Option<f64>>(10)?, "ai_name": r.get::<_, Option<String>>(11)?,
                }))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        total += items.iter().filter_map(|i| i["kcal"].as_f64()).sum::<f64>();
        m["id"] = json!(id);
        m["items"] = json!(items);
        meals.push(m);
    }
    let reactions = db
        .prepare("SELECT from_user, kind, created_at FROM reactions WHERE to_user = ?1 AND day = ?2 ORDER BY id")?
        .query_map((owner, &day), |r| {
            Ok(json!({ "from": r.get::<_, i64>(0)?, "kind": r.get::<_, String>(1)?, "at": r.get::<_, i64>(2)? }))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let (water_ml, weight) = crate::body::of_day(&db, owner, &day)?;
    let (exercises, burned) = crate::plan::of_day(&db, owner, &day)?;
    // For the water goal: the latest weight up to this day.
    let last_weight: Option<f64> = db
        .query_row(
            "SELECT weight FROM body_logs WHERE user_id = ?1 AND day <= ?2 AND weight IS NOT NULL ORDER BY day DESC LIMIT 1",
            (owner, &day),
            |r| r.get(0),
        )
        .optional()?;
    Ok(Json(json!({
        "day": day, "meals": meals, "total_kcal": total, "reactions": reactions, "water_ml": water_ml, "weight": weight,
        "exercises": exercises, "burned": burned, "last_weight": last_weight,
    })))
}

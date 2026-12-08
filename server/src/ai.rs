//! AI food recognition, server side. The laptop worker (`calmate worker`) takes
//! pending meals, reads their photo and posts English dish names with grams.
//! Names are matched to the food DB through `food_alias`, so the DB decides the
//! nutrients; unmatched dishes keep the model's kcal guess. The meal then waits
//! in `review` until someone confirms it, and their corrections teach new aliases.

use std::path::Path as FsPath;
use std::time::Duration;

use axum::Json;
use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::{ApiError, AppState, now};

/// Schema version 6.
pub(crate) const SCHEMA: &str = "
CREATE TABLE food_alias(alias TEXT PRIMARY KEY, food_id INTEGER NOT NULL, hits INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID;
ALTER TABLE meal_items ADD COLUMN ai_name TEXT /* the worker's dish name, kept for alias learning */;
ALTER TABLE meals ADD COLUMN ai_tries INTEGER NOT NULL DEFAULT 0;
ALTER TABLE meals ADD COLUMN ai_taken INTEGER /* unix time the worker last took it */;
";

const ALIASES: &str = include_str!("../assets/aliases.tsv");

/// Meals older than this are left alone (an old diary shouldn't change under the user).
const WINDOW: i64 = 3 * 24 * 3600;
/// A taken meal goes back to the queue when no result came in this long.
const LEASE: i64 = 300;
pub(crate) const TRIES: i64 = 3;
/// New meals wait this long, so items the phone sends right after the photo win.
pub(crate) const SETTLE: i64 = 3;

/// Adds the shipped aliases; learned ones are never overwritten.
pub(crate) fn seed_aliases(db: &mut Connection) -> rusqlite::Result<()> {
    let tx = db.transaction()?;
    {
        let mut ins = tx.prepare(
            "INSERT OR IGNORE INTO food_alias(alias, food_id) SELECT ?1, id FROM foods WHERE name = ?2 AND maker IS NULL ORDER BY id LIMIT 1",
        )?;
        for (en, ko) in ALIASES.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')) {
            ins.execute((normalize(en), ko))?;
        }
    }
    tx.commit()
}

/// Reads the worker's secret, or makes one on first run.
pub(crate) fn load_or_create_token(path: &FsPath) -> std::io::Result<String> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(t.trim().to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let mut raw = [0u8; 32];
            getrandom::fill(&mut raw).map_err(|e| std::io::Error::other(e.to_string()))?;
            let token: String = raw.iter().map(|b| format!("{b:02x}")).collect();
            std::fs::write(path, &token)?;
            Ok(token)
        }
        Err(e) => Err(e),
    }
}

/// The laptop worker, by `Authorization: Bearer <data_dir/worker.token>`.
pub(crate) struct Worker;

impl FromRequestParts<AppState> for Worker {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, ApiError> {
        let given = parts.headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer "));
        // Digests compared, so the time taken says nothing about the token.
        match given {
            Some(t) if Sha256::digest(t) == Sha256::digest(&st.0.worker_token) => Ok(Worker),
            _ => Err(ApiError::Unauthorized),
        }
    }
}

/// Lowercase words of letters and digits: "Kimchi-Fried Rice!" → "kimchi fried rice".
pub(crate) fn normalize(name: &str) -> String {
    name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// The DB food for a dish name: the longest run of words with an alias wins
/// ("white rice bowl" → "white rice"), plain plurals included; names the model
/// already wrote in Korean match a generic food of that exact name.
fn resolve(db: &Connection, name: &str) -> rusqlite::Result<Option<i64>> {
    let n = normalize(name);
    let words: Vec<&str> = n.split(' ').take(8).collect();
    let mut alias = db.prepare_cached("SELECT food_id FROM food_alias WHERE alias = ?1")?;
    for len in (1..=words.len()).rev() {
        for start in 0..=words.len() - len {
            let run = words[start..start + len].join(" ");
            // Plurals: "dumplings" → "dumpling", "dishes" → "dish".
            for key in [Some(run.as_str()), run.strip_suffix('s'), run.strip_suffix("es")].into_iter().flatten() {
                if let Some(id) = alias.query_row([key], |r| r.get(0)).optional()? {
                    return Ok(Some(id));
                }
            }
        }
    }
    db.prepare_cached("SELECT id FROM foods WHERE name = ?1 AND maker IS NULL ORDER BY id LIMIT 1")?
        .query_row([name.trim()], |r| r.get(0))
        .optional()
}

/// A correction in the app: from now on `ai_name` means `food_id`.
pub(crate) fn learn(db: &Connection, ai_name: &str, food_id: i64) -> rusqlite::Result<()> {
    let key = normalize(ai_name);
    if key.is_empty() {
        return Ok(());
    }
    db.prepare_cached(
        "INSERT INTO food_alias(alias, food_id, hits) VALUES(?1, ?2, 1)
         ON CONFLICT(alias) DO UPDATE SET food_id = excluded.food_id, hits = hits + 1",
    )?
    .execute((key, food_id))?;
    Ok(())
}

/// Takes the newest meal that still needs recognising.
fn claim(db: &Connection) -> rusqlite::Result<Option<i64>> {
    db.query_row(
        "UPDATE meals SET ai_taken = ?1, ai_tries = ai_tries + 1 WHERE id = (
           SELECT m.id FROM meals m WHERE m.status = 'pending' AND m.ai_tries < ?2
             AND m.created_at BETWEEN ?1 - ?3 AND ?1 - ?4 AND (m.ai_taken IS NULL OR m.ai_taken < ?1 - ?5)
             AND NOT EXISTS(SELECT 1 FROM meal_items i WHERE i.meal_id = m.id)
           ORDER BY m.id DESC LIMIT 1)
         RETURNING id",
        (now(), TRIES, WINDOW, SETTLE, LEASE),
        |r| r.get(0),
    )
    .optional()
}

/// Wakes a waiting worker once a new meal has settled.
pub(crate) fn wake_after_settle(st: &AppState) {
    let st = st.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(SETTLE as u64 + 1)).await;
        st.0.jobs.notify_waiters();
    });
}

#[derive(Deserialize)]
pub(crate) struct Wait {
    /// Seconds to hold the request open when there is no work (long-poll), at most 60.
    wait: Option<u64>,
}

/// `{ id }` of a meal to recognise, or 204 when none came in time.
pub(crate) async fn next(State(st): State<AppState>, _: Worker, Query(w): Query<Wait>) -> Result<Response, ApiError> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(w.wait.unwrap_or(0).min(60));
    loop {
        // Registered before looking, so a meal added in between still wakes us.
        let woken = st.0.jobs.notified();
        tokio::pin!(woken);
        woken.as_mut().enable();
        if let Some(id) = claim(&st.db())? {
            return Ok(Json(json!({ "id": id })).into_response());
        }
        if tokio::time::timeout_at(deadline, woken).await.is_err() {
            return Ok(StatusCode::NO_CONTENT.into_response());
        }
    }
}

pub(crate) async fn photo(State(st): State<AppState>, _: Worker, Path(id): Path<i64>) -> Result<impl IntoResponse, ApiError> {
    let bytes = tokio::fs::read(st.0.photos.join(format!("{id}.jpg"))).await.map_err(|_| ApiError::NotFound)?;
    Ok(([(header::CONTENT_TYPE, "image/jpeg")], bytes))
}

#[derive(Deserialize)]
pub(crate) struct Found {
    name: String,
    grams: f64,
    /// The model's own guess, used only when the DB has no match.
    kcal: Option<f64>,
}

#[derive(Deserialize)]
pub(crate) struct Recognised {
    id: i64,
    items: Vec<Found>,
}

/// Fills a pending meal with what the model saw and puts it up for review.
/// A meal someone already filled in (or deleted) is left as it is.
pub(crate) async fn result(State(st): State<AppState>, _: Worker, Json(r): Json<Recognised>) -> Result<Json<serde_json::Value>, ApiError> {
    let ok = |f: f64, max: f64| f.is_finite() && (0.0..=max).contains(&f);
    if r.items.len() > 12 || r.items.iter().any(|i| i.name.trim().is_empty() || i.name.len() > 80 || !ok(i.grams, 5000.0)) {
        return Err(ApiError::BadRequest("up to 12 items, each a name and 0-5000 grams"));
    }
    let owner = {
        let mut db = st.db();
        let tx = db.transaction()?;
        let meal: Option<(i64, String)> = tx.query_row("SELECT user_id, status FROM meals WHERE id = ?1", [r.id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let (owner, status) = meal.ok_or(ApiError::NotFound)?;
        let filled: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM meal_items WHERE meal_id = ?1)", [r.id], |r| r.get(0))?;
        if status != "pending" || filled {
            return Ok(Json(json!({ "applied": false })));
        }
        if r.items.is_empty() {
            // Nothing recognisable: don't try this photo again.
            tx.execute("UPDATE meals SET ai_tries = ?1 WHERE id = ?2", (TRIES, r.id))?;
            tx.commit()?;
            return Ok(Json(json!({ "applied": false })));
        }
        {
            let mut food = tx.prepare_cached("SELECT name, kcal, carb, protein, fat, fiber, sugar, sodium FROM foods WHERE id = ?1")?;
            let mut ins = tx.prepare_cached(
                "INSERT INTO meal_items(meal_id, food_id, label, grams, kcal, carb, protein, fat, fiber, sugar, sodium, source, ai_name)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'ai', ?12)",
            )?;
            for i in &r.items {
                let g = i.grams.round();
                let name = i.name.trim();
                let r1 = |v: Option<f64>| v.map(|v| (v * g / 10.0).round() / 10.0);
                match resolve(&tx, name)? {
                    Some(id) => {
                        let (label, kcal, carb, protein, fat, fiber, sugar, sodium) = food.query_row([id], |f| {
                            Ok((f.get::<_, String>(0)?, f.get::<_, f64>(1)?, f.get(2)?, f.get(3)?, f.get(4)?, f.get(5)?, f.get(6)?, f.get(7)?))
                        })?;
                        let kcal = (kcal * g / 100.0).round();
                        ins.execute(rusqlite::params![r.id, id, label, g, kcal, r1(carb), r1(protein), r1(fat), r1(fiber), r1(sugar), r1(sodium), name])?;
                    }
                    None => {
                        let kcal = i.kcal.filter(|k| ok(*k, 5000.0)).unwrap_or(0.0).round();
                        ins.execute(rusqlite::params![r.id, None::<i64>, name, g, kcal, None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>, name])?;
                    }
                }
            }
        }
        tx.execute("UPDATE meals SET status = 'review', updated_at = ?1 WHERE id = ?2", (now(), r.id))?;
        tx.commit()?;
        owner
    };
    crate::events::changed(&st, owner);
    Ok(Json(json!({ "applied": true })))
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn names_are_normalized() {
        assert_eq!(normalize("  Kimchi-Fried Rice! "), "kimchi fried rice");
        assert_eq!(normalize("Jjajangmyeon (black bean)"), "jjajangmyeon black bean");
        assert_eq!(normalize("짜장면"), "짜장면");
    }
}

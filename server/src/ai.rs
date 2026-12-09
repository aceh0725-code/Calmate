//! AI food recognition, server side. The laptop worker (`calmate worker`) takes
//! pending meals, reads their photo and posts English dish names with grams.
//! Names are matched to the food DB through `food_alias`, so the DB decides the
//! nutrients; unmatched dishes keep the model's kcal guess. The meal then waits
//! in `review` until someone confirms it, and their corrections teach new aliases.

use std::path::Path as FsPath;
use std::sync::atomic::Ordering;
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

/// One short tip per meal from the laptop model, in both app languages.
pub(crate) const TIPS: &str = "
ALTER TABLE meals ADD COLUMN tip TEXT /* {\"ko\": .., \"zh\": ..} */;
ALTER TABLE meals ADD COLUMN tip_tries INTEGER NOT NULL DEFAULT 0;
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
            Some(t) if Sha256::digest(t) == Sha256::digest(&st.0.worker_token) => {
                st.0.worker_seen.store(now(), Ordering::Relaxed);
                Ok(Worker)
            }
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

/// Wakes a waiting worker once a new meal has settled; with no worker
/// around (laptop off), the NAS recognises the meal itself.
pub(crate) fn wake_after_settle(st: &AppState) {
    let st = st.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(SETTLE as u64 + 1)).await;
        st.0.jobs.notify_waiters();
        if now() - st.0.worker_seen.load(Ordering::Relaxed) > WORKER_GONE {
            tokio::task::spawn_blocking(move || nas_fallback(&st));
        }
    });
}

/// A worker long-polls at most 60 s at a time, so after this long it is gone.
const WORKER_GONE: i64 = 90;
/// Below this CLIP score the NAS leaves the meal for the laptop or the user.
const MIN_SCORE: f32 = 0.25;

/// Recognises waiting meals with the phone's CLIP model, one at a time.
fn nas_fallback(st: &AppState) {
    let _one_at_a_time = st.0.cutting.lock().unwrap_or_else(|e| e.into_inner());
    if !st.0.ai_dir.join("clip.onnx").exists() {
        return;
    }
    loop {
        let next = claim(&st.db()); // the lock must be gone before the body takes it again
        let Ok(Some(id)) = next else { return };
        let Ok(jpeg) = std::fs::read(st.0.photos.join(format!("{id}.jpg"))) else { continue };
        let guess = match crate::clip::recognise(&jpeg, &st.0.ai_dir) {
            Ok(g) => g.filter(|(_, p)| *p >= MIN_SCORE),
            Err(e) => return eprintln!("nas clip meal {id}: {e}"),
        };
        let Some((label, _)) = guess else { continue };
        // A learned correction of this label wins over the shipped food.
        let grams = {
            let db = st.db();
            let food = resolve(&db, &label.zh).ok().flatten().unwrap_or(label.food);
            db.query_row("SELECT ifnull(serving, 100) FROM foods WHERE id = ?1", [food], |r| r.get(0)).unwrap_or(100.0)
        };
        if let Err(e) = apply(st, id, &[Found { name: label.zh, grams, kcal: None }]) {
            eprintln!("nas clip meal {id}: {e:?}");
        }
    }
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
    Ok(Json(json!({ "applied": apply(&st, r.id, &r.items)? })))
}

fn apply(st: &AppState, id: i64, items: &[Found]) -> Result<bool, ApiError> {
    let ok = |f: f64, max: f64| f.is_finite() && (0.0..=max).contains(&f);
    let owner = {
        let mut db = st.db();
        let tx = db.transaction()?;
        let meal: Option<(i64, String)> = tx.query_row("SELECT user_id, status FROM meals WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let (owner, status) = meal.ok_or(ApiError::NotFound)?;
        let filled: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM meal_items WHERE meal_id = ?1)", [id], |r| r.get(0))?;
        if status != "pending" || filled {
            return Ok(false);
        }
        if items.is_empty() {
            // Nothing recognisable: don't try this photo again.
            tx.execute("UPDATE meals SET ai_tries = ?1 WHERE id = ?2", (TRIES, id))?;
            tx.commit()?;
            return Ok(false);
        }
        {
            let mut food = tx.prepare_cached("SELECT name, kcal, carb, protein, fat, fiber, sugar, sodium FROM foods WHERE id = ?1")?;
            let mut ins = tx.prepare_cached(
                "INSERT INTO meal_items(meal_id, food_id, label, grams, kcal, carb, protein, fat, fiber, sugar, sodium, source, ai_name)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'ai', ?12)",
            )?;
            for i in items {
                let g = i.grams.round();
                let name = i.name.trim();
                let r1 = |v: Option<f64>| v.map(|v| (v * g / 10.0).round() / 10.0);
                match resolve(&tx, name)? {
                    Some(food_id) => {
                        let (label, kcal, carb, protein, fat, fiber, sugar, sodium) = food.query_row([food_id], |f| {
                            Ok((f.get::<_, String>(0)?, f.get::<_, f64>(1)?, f.get(2)?, f.get(3)?, f.get(4)?, f.get(5)?, f.get(6)?, f.get(7)?))
                        })?;
                        let kcal = (kcal * g / 100.0).round();
                        ins.execute(rusqlite::params![id, food_id, label, g, kcal, r1(carb), r1(protein), r1(fat), r1(fiber), r1(sugar), r1(sodium), name])?;
                    }
                    None => {
                        let kcal = i.kcal.filter(|k| ok(*k, 5000.0)).unwrap_or(0.0).round();
                        ins.execute(rusqlite::params![id, None::<i64>, name, g, kcal, None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>, name])?;
                    }
                }
            }
        }
        tx.execute("UPDATE meals SET status = 'review', updated_at = ?1 WHERE id = ?2", (now(), id))?;
        tx.commit()?;
        owner
    };
    crate::events::changed(st, owner);
    Ok(true)
}

/// A meal for the laptop to write a tip about: named, from the last two days,
/// newest first, without a tip yet. Each meal is handed out at most twice.
pub(crate) async fn tip_next(State(st): State<AppState>, _: Worker) -> Result<Response, ApiError> {
    let db = st.db();
    let job: Option<(i64, i64)> = db
        .query_row(
            "SELECT m.id, u.kcal_goal FROM meals m JOIN users u ON u.id = m.user_id
             WHERE m.tip IS NULL AND m.tip_tries < 2 AND m.status IN ('review', 'confirmed') AND m.created_at > ?1
               AND EXISTS(SELECT 1 FROM meal_items WHERE meal_id = m.id) ORDER BY m.id DESC LIMIT 1",
            [now() - 2 * 86400],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((id, goal)) = job else { return Ok(StatusCode::NO_CONTENT.into_response()) };
    db.execute("UPDATE meals SET tip_tries = tip_tries + 1 WHERE id = ?1", [id])?;
    let mut q = db.prepare("SELECT label, grams, kcal, carb, protein, fat, sugar, sodium FROM meal_items WHERE meal_id = ?1 ORDER BY id")?;
    let items = q
        .query_map([id], |r| {
            Ok(json!({ "label": r.get::<_, String>(0)?, "grams": r.get::<_, f64>(1)?, "kcal": r.get::<_, f64>(2)?,
                "carb": r.get::<_, Option<f64>>(3)?, "protein": r.get::<_, Option<f64>>(4)?, "fat": r.get::<_, Option<f64>>(5)?,
                "sugar": r.get::<_, Option<f64>>(6)?, "sodium": r.get::<_, Option<f64>>(7)? }))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(json!({ "id": id, "goal": goal, "items": items })).into_response())
}

#[derive(Deserialize)]
pub(crate) struct Tip {
    id: i64,
    ko: String,
    zh: String,
}

/// Stores the tip unless the meal already has one (or was changed and lost it).
pub(crate) async fn tip(State(st): State<AppState>, _: Worker, Json(t): Json<Tip>) -> Result<Json<serde_json::Value>, ApiError> {
    let (ko, zh) = (t.ko.trim(), t.zh.trim());
    let fits = |s: &str| (1..=120).contains(&s.chars().count());
    if !fits(ko) || !fits(zh) {
        return Err(ApiError::BadRequest("ko and zh: 1-120 characters each"));
    }
    let owner: Option<i64> = {
        let db = st.db();
        let owner = db.query_row("SELECT user_id FROM meals WHERE id = ?1 AND tip IS NULL", [t.id], |r| r.get(0)).optional()?;
        if owner.is_some() {
            db.execute("UPDATE meals SET tip = ?1 WHERE id = ?2", (json!({ "ko": ko, "zh": zh }).to_string(), t.id))?;
        }
        owner
    };
    if let Some(o) = owner {
        crate::events::changed(&st, o);
    }
    Ok(Json(json!({ "applied": owner.is_some() })))
}

/// Private extras copied into `data_dir/ai/` (personal-use data, not in git):
/// `foods-extra.tsv` adds dishes in the foods.tsv layout (a 13th column, the
/// source, is ignored), `aliases-extra.tsv` English names for them, and the
/// CLIP labels of `dishes.json` become aliases too. Re-read on every start.
pub(crate) fn load_extra(db: &mut Connection, dir: &FsPath) -> Result<(), Box<dyn std::error::Error>> {
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
    let tx = db.transaction()?;
    if let Some(text) = read("foods-extra.tsv") {
        let mut ins = tx.prepare("INSERT OR REPLACE INTO foods VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)")?;
        let opt = |s: &str| (!s.is_empty()).then(|| s.to_owned());
        for line in text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            let f: Vec<&str> = line.split('\t').collect();
            let [id, name, maker, unit, serving, kcal, carb, protein, fat, fiber, sugar, sodium, ..] = f[..] else {
                return Err(format!("bad foods-extra row: {line}").into());
            };
            ins.execute(rusqlite::params![id.parse::<i64>()?, name, opt(maker), unit, opt(serving), kcal, opt(carb), opt(protein), opt(fat), opt(fiber), opt(sugar), opt(sodium)])?;
        }
    }
    if let Some(text) = read("aliases-extra.tsv") {
        let mut ins = tx.prepare(
            "INSERT OR IGNORE INTO food_alias(alias, food_id) SELECT ?1, id FROM foods WHERE name = ?2 AND maker IS NULL ORDER BY id LIMIT 1",
        )?;
        for (en, name) in text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')) {
            ins.execute((normalize(en), name))?;
        }
    }
    if let Ok(d) = crate::clip::dishes(dir) {
        let mut ins = tx.prepare("INSERT OR IGNORE INTO food_alias(alias, food_id) SELECT ?1, id FROM foods WHERE id = ?2")?;
        for l in d.labels {
            ins.execute((normalize(&l.zh), l.food))?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// The phone's dish list: each CLIP label with the food it stands for now
/// (learned corrections included), or 404 when the NAS has no model files.
pub(crate) async fn dishes(State(st): State<AppState>, _: crate::auth::User) -> Result<Json<serde_json::Value>, ApiError> {
    let d = crate::clip::dishes(&st.0.ai_dir).map_err(|_| ApiError::NotFound)?;
    let db = st.db();
    let mut food = db.prepare_cached(&format!("SELECT {} FROM foods WHERE id = ?1", crate::foods::COLUMNS))?;
    let mut out = Vec::with_capacity(d.labels.len());
    for l in d.labels {
        let id = resolve(&db, &l.zh)?.unwrap_or(l.food);
        out.push(json!({ "zh": l.zh, "food": food.query_row([id], crate::foods::food_json).optional()? }));
    }
    Ok(Json(json!({ "labels": out })))
}

/// The CLIP model and its text features for the phone, to signed-in users only.
pub(crate) async fn file(State(st): State<AppState>, _: crate::auth::User, Path(name): Path<String>, req: axum::extract::Request) -> Result<Response, ApiError> {
    use tower::ServiceExt;
    if !["clip.onnx", "text.bin"].contains(&name.as_str()) {
        return Err(ApiError::NotFound);
    }
    let r = tower_http::services::ServeFile::new(st.0.ai_dir.join(&name)).oneshot(req).await.map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(r.into_response())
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

//! Water and weight per day, and the per-day totals the history screen draws.
use std::collections::BTreeMap;

use axum::Json;
use axum::extract::{Path, Query, State};
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::User;
use crate::meals::valid_day;
use crate::{ApiError, AppState, check_access};

/// (water in ml, weight in kg) logged for one day.
pub(crate) fn of_day(db: &Connection, uid: i64, day: &str) -> rusqlite::Result<(i64, Option<f64>)> {
    Ok(db
        .query_row("SELECT water_ml, weight FROM body_logs WHERE user_id = ?1 AND day = ?2", (uid, day), |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .unwrap_or((0, None)))
}

#[derive(Deserialize)]
pub(crate) struct Body {
    water_ml: Option<i64>,
    /// Kilograms; 0 clears it.
    weight: Option<f64>,
}

/// Logs my own water and/or weight for a day.
pub(crate) async fn set(State(st): State<AppState>, User(uid): User, Path(day): Path<String>, Json(b): Json<Body>) -> Result<Json<Value>, ApiError> {
    if !valid_day(&day) {
        return Err(ApiError::BadRequest("day must be YYYY-MM-DD"));
    }
    if b.water_ml.is_some_and(|w| !(0..=10_000).contains(&w)) || b.weight.is_some_and(|w| !(0.0..=400.0).contains(&w)) {
        return Err(ApiError::BadRequest("water_ml must be 0-10000 and weight 0-400"));
    }
    let db = st.db();
    let (mut water, mut weight) = of_day(&db, uid, &day)?;
    if let Some(w) = b.water_ml {
        water = w;
    }
    if let Some(w) = b.weight {
        weight = (w > 0.0).then_some(w);
    }
    db.execute(
        "INSERT INTO body_logs(user_id, day, water_ml, weight) VALUES(?1, ?2, ?3, ?4)
         ON CONFLICT(user_id, day) DO UPDATE SET water_ml = excluded.water_ml, weight = excluded.weight",
        (uid, &day, water, weight),
    )?;
    drop(db);
    crate::events::changed(&st, uid);
    Ok(Json(json!({ "water_ml": water, "weight": weight })))
}

/// My first and latest logged weight, for the history screen's weight summary
/// (the history rows would need every day since the start).
pub(crate) async fn weights(State(st): State<AppState>, User(uid): User) -> Result<Json<Value>, ApiError> {
    let db = st.db();
    let one = |order: &str| -> rusqlite::Result<Option<f64>> {
        db.query_row(
            &format!("SELECT weight FROM body_logs WHERE user_id = ?1 AND weight IS NOT NULL ORDER BY day {order} LIMIT 1"),
            [uid],
            |r| r.get(0),
        )
        .optional()
    };
    Ok(Json(json!({ "first": one("ASC")?, "last": one("DESC")? })))
}

#[derive(Deserialize)]
pub(crate) struct Range {
    /// Whose history; defaults to the caller.
    user: Option<i64>,
    from: String,
    to: String,
}

/// Every day from `from` to `to` that has a meal, water or weight:
/// `[{day, kcal, carb, protein, fat, fiber, sugar, sodium, meals, water_ml, weight, burned}]`, oldest first.
pub(crate) async fn history(State(st): State<AppState>, User(uid): User, Query(q): Query<Range>) -> Result<Json<Value>, ApiError> {
    if !valid_day(&q.from) || !valid_day(&q.to) || q.from > q.to {
        return Err(ApiError::BadRequest("from and to must be YYYY-MM-DD, from <= to"));
    }
    let owner = q.user.unwrap_or(uid);
    let db = st.db();
    check_access(&db, uid, owner)?;
    let mut days: BTreeMap<String, Value> = BTreeMap::new();
    let blank = |d: &str| {
        json!({ "day": d, "kcal": 0, "carb": 0, "protein": 0, "fat": 0, "fiber": 0, "sugar": 0, "sodium": 0, "meals": 0, "water_ml": 0, "weight": null, "burned": 0 })
    };
    let r1 = |v: f64| (v * 10.0).round() / 10.0;
    let mut meals = db.prepare(
        "SELECT m.day, count(DISTINCT m.id), ifnull(sum(i.kcal), 0), ifnull(sum(i.carb), 0), ifnull(sum(i.protein), 0), ifnull(sum(i.fat), 0),
                ifnull(sum(i.fiber), 0), ifnull(sum(i.sugar), 0), ifnull(sum(i.sodium), 0)
         FROM meals m LEFT JOIN meal_items i ON i.meal_id = m.id
         WHERE m.user_id = ?1 AND m.day BETWEEN ?2 AND ?3 GROUP BY m.day",
    )?;
    let rows = meals.query_map((owner, &q.from, &q.to), |r| {
        let f = |i| r.get::<_, f64>(i);
        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, [f(2)?, f(3)?, f(4)?, f(5)?, f(6)?, f(7)?, f(8)?]))
    })?;
    for row in rows {
        let (d, n, [kcal, carb, protein, fat, fiber, sugar, sodium]) = row?;
        let v = days.entry(d.clone()).or_insert_with(|| blank(&d));
        v["meals"] = json!(n);
        v["kcal"] = json!(kcal.round());
        v["carb"] = json!(r1(carb));
        v["protein"] = json!(r1(protein));
        v["fat"] = json!(r1(fat));
        v["fiber"] = json!(r1(fiber));
        v["sugar"] = json!(r1(sugar));
        v["sodium"] = json!(sodium.round());
    }
    let mut body = db.prepare("SELECT day, water_ml, weight FROM body_logs WHERE user_id = ?1 AND day BETWEEN ?2 AND ?3")?;
    let rows = body.query_map((owner, &q.from, &q.to), |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, Option<f64>>(2)?)))?;
    for row in rows {
        let (d, water, weight) = row?;
        let v = days.entry(d.clone()).or_insert_with(|| blank(&d));
        v["water_ml"] = json!(water);
        v["weight"] = json!(weight);
    }
    let mut ex = db.prepare("SELECT day, sum(kcal) FROM exercises WHERE user_id = ?1 AND day BETWEEN ?2 AND ?3 GROUP BY day")?;
    let rows = ex.query_map((owner, &q.from, &q.to), |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)))?;
    for row in rows {
        let (d, burned) = row?;
        days.entry(d.clone()).or_insert_with(|| blank(&d))["burned"] = json!(burned.round());
    }
    Ok(Json(json!(days.into_values().collect::<Vec<_>>())))
}

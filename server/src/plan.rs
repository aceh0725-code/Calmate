//! Exercise log, plan settings (target weight, fasting, reminders) and the
//! background job that sends meal reminders and "fast done" pushes.
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::User;
use crate::meals::valid_day;
use crate::push::{self, Note};
use crate::{ApiError, AppState, now};

/// Exercise kinds and their MET (Compendium of Physical Activities, rounded).
const KINDS: [(&str, f64); 12] = [
    ("walk", 3.5), ("brisk", 4.3), ("run", 8.0), ("cycle", 6.8), ("swim", 6.0), ("gym", 5.0),
    ("yoga", 2.5), ("hike", 6.0), ("dance", 5.0), ("stairs", 8.0), ("badminton", 5.5), ("ball", 7.0),
];

/// Today's exercises `[{id, kind, minutes, kcal}]` and the kcal they burned.
pub(crate) fn of_day(db: &Connection, uid: i64, day: &str) -> rusqlite::Result<(Vec<Value>, f64)> {
    let list = db
        .prepare_cached("SELECT id, kind, minutes, kcal FROM exercises WHERE user_id = ?1 AND day = ?2 ORDER BY id")?
        .query_map((uid, day), |r| {
            Ok(json!({ "id": r.get::<_, i64>(0)?, "kind": r.get::<_, String>(1)?, "minutes": r.get::<_, i64>(2)?, "kcal": r.get::<_, f64>(3)? }))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let burned = list.iter().filter_map(|e| e["kcal"].as_f64()).sum();
    Ok((list, burned))
}

#[derive(Deserialize)]
pub(crate) struct Exercise {
    day: String,
    kind: String,
    minutes: i64,
}

/// Logs my exercise; kcal = MET × my latest weight (60 kg if never logged) × hours.
pub(crate) async fn add_exercise(State(st): State<AppState>, User(uid): User, Json(e): Json<Exercise>) -> Result<impl axum::response::IntoResponse, ApiError> {
    let met = KINDS.iter().find(|k| k.0 == e.kind).map(|k| k.1);
    let (Some(met), true, true) = (met, valid_day(&e.day), (1..=600).contains(&e.minutes)) else {
        return Err(ApiError::BadRequest("day must be YYYY-MM-DD, kind a known exercise, minutes 1-600"));
    };
    let db = st.db();
    let weight: f64 = db
        .query_row(
            "SELECT weight FROM body_logs WHERE user_id = ?1 AND day <= ?2 AND weight IS NOT NULL ORDER BY day DESC LIMIT 1",
            (uid, &e.day),
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(60.0);
    let kcal = (met * weight * e.minutes as f64 / 60.0).round();
    db.execute(
        "INSERT INTO exercises(user_id, day, kind, minutes, kcal, created_at) VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
        (uid, &e.day, &e.kind, e.minutes, kcal, now()),
    )?;
    let id = db.last_insert_rowid();
    drop(db);
    crate::events::changed(&st, uid);
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "kcal": kcal }))))
}

pub(crate) async fn drop_exercise(State(st): State<AppState>, User(uid): User, Path(id): Path<i64>) -> Result<StatusCode, ApiError> {
    let n = st.db().execute("DELETE FROM exercises WHERE id = ?1 AND user_id = ?2", (id, uid))?;
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    crate::events::changed(&st, uid);
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub(crate) struct Settings {
    /// Kilograms; 0 clears it.
    weight_goal: Option<f64>,
    fast_hours: Option<i64>,
    /// true starts fasting now, false stops it.
    fast: Option<bool>,
    remind: Option<bool>,
    /// The phone's offset from UTC in minutes (for reminder times).
    tz: Option<i64>,
}

pub(crate) async fn settings(State(st): State<AppState>, User(uid): User, Json(s): Json<Settings>) -> Result<StatusCode, ApiError> {
    if s.weight_goal.is_some_and(|w| !(0.0..=400.0).contains(&w))
        || s.fast_hours.is_some_and(|h| !(12..=23).contains(&h))
        || s.tz.is_some_and(|z| !(-720..=840).contains(&z))
    {
        return Err(ApiError::BadRequest("weight_goal 0-400, fast_hours 12-23, tz -720..840"));
    }
    let db = st.db();
    if let Some(w) = s.weight_goal {
        db.execute("UPDATE users SET weight_goal = ?1 WHERE id = ?2", ((w > 0.0).then_some(w), uid))?;
    }
    if let Some(h) = s.fast_hours {
        db.execute("UPDATE users SET fast_hours = ?1 WHERE id = ?2", (h, uid))?;
    }
    if let Some(f) = s.fast {
        db.execute("UPDATE users SET fast_start = ?1 WHERE id = ?2", (f.then(now), uid))?;
    }
    if let Some(r) = s.remind {
        db.execute("UPDATE users SET remind = ?1 WHERE id = ?2", (r, uid))?;
    }
    if let Some(z) = s.tz {
        db.execute("UPDATE users SET tz = ?1 WHERE id = ?2", (z, uid))?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Local minute of day when each meal is reminded if nothing is logged yet.
const REMIND_AT: [(&str, i64); 3] = [("breakfast", 9 * 60 + 30), ("lunch", 13 * 60), ("dinner", 19 * 60 + 30)];

/// Once a minute: meal reminders and finished fasts.
pub fn spawn_reminders(st: AppState) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(60));
        loop {
            tick.tick().await;
            if let Err(e) = reminders(&st, now()) {
                eprintln!("reminders: {e}");
            }
        }
    });
}

/// Sends what is due at unix time `t`, each at most once; returns what it sent as (user, key).
pub fn reminders(st: &AppState, t: i64) -> rusqlite::Result<Vec<(i64, String)>> {
    let mut due: Vec<(i64, Note<'static>, String)> = Vec::new();
    {
        let db = st.db();
        let users = db
            .prepare("SELECT id, remind, tz, fast_start, fast_hours FROM users WHERE remind = 1 OR fast_start IS NOT NULL")?
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, bool>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<i64>>(3)?, r.get::<_, i64>(4)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        for (uid, remind, tz, fast_start, fast_hours) in users {
            if let Some(s) = fast_start.filter(|s| t >= s + fast_hours * 3600) {
                due.push((uid, Note::FastDone { hours: fast_hours }, format!("fast:{s}")));
            }
            if !remind {
                continue;
            }
            let local = t + tz * 60;
            let minute = local.rem_euclid(86_400) / 60;
            // The diary day starts at 01:00 (ui.ts dayOf).
            let day = chrono_day(local - 3600);
            for (meal, at) in REMIND_AT {
                if !(at..at + 30).contains(&minute) {
                    continue;
                }
                let logged: bool = db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM meals WHERE user_id = ?1 AND day = ?2 AND meal_type = ?3)",
                    (uid, &day, meal),
                    |r| r.get(0),
                )?;
                if !logged {
                    due.push((uid, Note::Remind { meal }, format!("{meal}:{day}")));
                }
            }
        }
    }
    let mut sent = st.0.reminded.lock().unwrap_or_else(|e| e.into_inner());
    if sent.len() > 10_000 {
        sent.clear();
    }
    let mut out = Vec::new();
    for (uid, note, key) in due {
        if sent.insert((uid, key.clone())) {
            push::notify(st, uid, note);
            out.push((uid, key));
        }
    }
    Ok(out)
}

/// `YYYY-MM-DD` of a unix time already shifted to local time (civil-from-days).
fn chrono_day(local: i64) -> String {
    let z = local.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    #[test]
    fn civil_day() {
        assert_eq!(super::chrono_day(0), "1970-01-01");
        assert_eq!(super::chrono_day(1_796_688_000), "2026-12-08"); // 2026-12-08 00:00 UTC
        assert_eq!(super::chrono_day(951_782_400), "2000-02-29");
    }
}

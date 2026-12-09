//! Food nutrition DB (MFDS open data, built by `tools/foods.py`) and its search.
use std::io::Read;

use axum::Json;
use axum::extract::{Query, State};
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::User;
use crate::{ApiError, AppState};

/// id, name, maker, unit (g/ml), serving, then kcal, carb, protein, fat, fiber,
/// sugar (g) and sodium (mg) per 100 g or ml.
const DATA: &[u8] = include_bytes!("../assets/foods.tsv.gz");

pub(crate) const SCHEMA: &str = "
CREATE TABLE foods(
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, maker TEXT, unit TEXT NOT NULL, serving REAL,
  kcal REAL NOT NULL, carb REAL, protein REAL, fat REAL, fiber REAL, sugar REAL, sodium REAL);
";

/// Fills the foods table on first start (about 17,000 rows).
pub(crate) fn load_if_empty(db: &mut Connection) -> Result<(), Box<dyn std::error::Error>> {
    if db.query_row("SELECT EXISTS(SELECT 1 FROM foods)", [], |r| r.get::<_, bool>(0))? {
        return Ok(());
    }
    let mut text = String::new();
    flate2::read::GzDecoder::new(DATA).read_to_string(&mut text)?;
    let tx = db.transaction()?;
    {
        let mut ins = tx.prepare("INSERT INTO foods VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)")?;
        let opt = |s: &str| (!s.is_empty()).then(|| s.to_owned());
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            let [id, name, maker, unit, serving, kcal, carb, protein, fat, fiber, sugar, sodium] = f[..] else {
                return Err(format!("bad food row: {line}").into());
            };
            ins.execute(rusqlite::params![id.parse::<i64>()?, name, opt(maker), unit, opt(serving), kcal, opt(carb), protein, opt(fat), opt(fiber), opt(sugar), opt(sodium)])?;
        }
    }
    tx.commit()?;
    Ok(())
}

#[derive(Deserialize)]
pub(crate) struct Search {
    q: String,
}

/// Foods whose name (or maker) holds every word of `q`: exact name first, then
/// names that start with it, home and restaurant food before franchise menus.
/// Values are for one serving (100 g or ml when the data has no serving size).
pub(crate) async fn search(State(st): State<AppState>, User(_): User, Query(s): Query<Search>) -> Result<Json<Value>, ApiError> {
    let q = s.q.trim();
    let words: Vec<&str> = q.split_whitespace().take(4).collect();
    if words.is_empty() || q.chars().count() > 40 {
        return Ok(Json(json!([])));
    }
    let filter = (0..words.len()).map(|i| format!("instr(name || ' ' || ifnull(maker, ''), ?{}) > 0", i + 2)).collect::<Vec<_>>().join(" AND ");
    let sql = format!(
        "SELECT {COLUMNS} FROM foods WHERE {filter}
         ORDER BY name = ?1 DESC, instr(name, ?1) = 1 DESC, maker IS NOT NULL, length(name), name LIMIT 20"
    );
    let db = st.db();
    let mut stmt = db.prepare_cached(&sql)?;
    let params: Vec<&str> = std::iter::once(q).chain(words).collect();
    let rows = stmt
        .query_map(rusqlite::params_from_iter(params), food_json)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(json!(rows)))
}

pub(crate) const COLUMNS: &str = "id, name, maker, unit, ifnull(serving, 100), kcal, carb, protein, fat, fiber, sugar, sodium";

/// A `COLUMNS` row as the app's Food: values for one serving (100 g or ml when
/// the data has no serving size).
pub(crate) fn food_json(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    let r1 = |v: f64| (v * 10.0).round() / 10.0;
    let amount: f64 = r.get(4)?;
    let per = |v: Option<f64>| v.map(|v| r1(v * amount / 100.0));
    Ok(json!({
        "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "maker": r.get::<_, Option<String>>(2)?,
        "unit": r.get::<_, String>(3)?, "amount": amount,
        "kcal": (r.get::<_, f64>(5)? * amount / 100.0).round(),
        "carb": per(r.get(6)?), "protein": per(r.get(7)?), "fat": per(r.get(8)?),
        "fiber": per(r.get(9)?), "sugar": per(r.get(10)?), "sodium": per(r.get(11)?),
    }))
}

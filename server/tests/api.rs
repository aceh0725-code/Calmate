use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

struct T {
    app: Router,
    _dir: tempfile::TempDir,
    data: std::path::PathBuf,
    web: std::path::PathBuf,
    /// `Authorization` header value of the laptop worker.
    worker: String,
}

async fn setup() -> T {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let web = dir.path().join("web");
    std::fs::create_dir_all(&web).unwrap();
    std::fs::write(web.join("index.html"), "<!doctype html>calmate").unwrap();
    let cfg = calmate::Config { data_dir: data.clone(), web_dir: web.clone(), secure_cookie: false };
    let state = calmate::open(&cfg).unwrap();
    calmate::add_user(&state, "mine", "pw-me-123", 1800).unwrap();
    calmate::add_user(&state, "friend", "pw-friend-123", 1500).unwrap();
    calmate::add_user(&state, "stranger", "pw-stranger-123", 2000).unwrap();
    let worker = format!("Bearer {}", calmate::worker_token(&state));
    let app = calmate::router(state);
    let me = login(&app, "mine", "pw-me-123").await;
    let fr = login(&app, "friend", "pw-friend-123").await;
    befriend(&app, &me, &fr).await;
    T { app, _dir: dir, data, web, worker }
}

async fn me_of(app: &Router, cookie: &str) -> Value {
    let (s, b, _) = send(app, req("GET", "/api/me", Some(cookie), None)).await;
    assert_eq!(s, StatusCode::OK);
    json_of(&b)
}

/// `a` enters `b`'s invite code and `b` accepts.
async fn befriend(app: &Router, a: &str, b: &str) {
    let code = me_of(app, b).await["code"].as_str().unwrap().to_string();
    let (s, _, _) = send(app, req("POST", "/api/friends/requests", Some(a), Some(json!({"code": code})))).await;
    assert_eq!(s, StatusCode::CREATED);
    let id = me_of(app, b).await["incoming"][0]["id"].as_i64().unwrap();
    let (s, _, _) = send(app, req("POST", &format!("/api/friends/requests/{id}/accept"), Some(b), None)).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
}

async fn signup(app: &Router, name: &str, nickname: &str, pw: &str) -> (StatusCode, Option<String>) {
    let (s, _, h) = send(app, req("POST", "/api/signup", None, Some(json!({"name": name, "nickname": nickname, "password": pw})))).await;
    (s, h.get(header::SET_COOKIE).map(|c| c.to_str().unwrap().split(';').next().unwrap().to_string()))
}

async fn send(app: &Router, req: Request<Body>) -> (StatusCode, Vec<u8>, header::HeaderMap) {
    let res = app.clone().oneshot(req).await.unwrap();
    let (s, h) = (res.status(), res.headers().clone());
    (s, res.into_body().collect().await.unwrap().to_bytes().to_vec(), h)
}

fn req(method: &str, uri: &str, cookie: Option<&str>, body: Option<Value>) -> Request<Body> {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    match body {
        Some(v) => b.header(header::CONTENT_TYPE, "application/json").body(Body::from(v.to_string())).unwrap(),
        None => b.body(Body::empty()).unwrap(),
    }
}

async fn login(app: &Router, name: &str, pw: &str) -> String {
    let (s, _, h) = send(app, req("POST", "/api/login", None, Some(json!({"name": name, "password": pw})))).await;
    assert_eq!(s, StatusCode::OK);
    let c = h.get(header::SET_COOKIE).unwrap().to_str().unwrap();
    assert!(c.contains("HttpOnly"), "cookie must be HttpOnly: {c}");
    c.split(';').next().unwrap().to_string()
}

const JPEG: &[u8] = b"\xFF\xD8\xFF\xE0fake-jpeg-bytes\xFF\xD9";

fn upload(cookie: &str, day: &str) -> Request<Body> {
    upload_for(cookie, day, None)
}

/// Uploads a meal, optionally into another user's diary (`user` field).
fn upload_for(cookie: &str, day: &str, user: Option<i64>) -> Request<Body> {
    upload_with(cookie, day, user, JPEG, None)
}

fn upload_with(cookie: &str, day: &str, user: Option<i64>, photo: &[u8], sticker: Option<&[u8]>) -> Request<Body> {
    let bd = "XbOuNdArY";
    let mut body = Vec::new();
    let user = user.map(|u| u.to_string());
    let mut fields = vec![("day", day), ("meal_type", "lunch")];
    if let Some(u) = &user {
        fields.push(("user", u));
    }
    for (name, val) in fields {
        body.extend(format!("--{bd}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{val}\r\n").as_bytes());
    }
    body.extend(format!("--{bd}\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"a.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n").as_bytes());
    body.extend(photo);
    if let Some(st) = sticker {
        body.extend(format!("\r\n--{bd}\r\nContent-Disposition: form-data; name=\"sticker\"; filename=\"s\"\r\n\r\n").as_bytes());
        body.extend(st);
    }
    body.extend(format!("\r\n--{bd}--\r\n").as_bytes());
    Request::builder()
        .method("POST")
        .uri("/api/meals")
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={bd}"))
        .body(Body::from(body))
        .unwrap()
}

fn json_of(b: &[u8]) -> Value {
    serde_json::from_slice(b).unwrap()
}

#[tokio::test]
async fn health_and_auth_required() {
    let t = setup().await;
    assert_eq!(send(&t.app, req("GET", "/api/health", None, None)).await.0, StatusCode::OK);
    assert_eq!(send(&t.app, req("GET", "/api/me", None, None)).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(send(&t.app, req("GET", "/api/me", Some("sid=bogus"), None)).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn login_me_logout() {
    let t = setup().await;
    let (s, _, _) = send(&t.app, req("POST", "/api/login", None, Some(json!({"name": "mine", "password": "wrong"})))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _, _) = send(&t.app, req("POST", "/api/login", None, Some(json!({"name": "nobody", "password": "x"})))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    let c = login(&t.app, "mine", "pw-me-123").await;
    let (s, b, _) = send(&t.app, req("GET", "/api/me", Some(&c), None)).await;
    assert_eq!(s, StatusCode::OK);
    let me = json_of(&b);
    assert_eq!(me["name"], "mine");
    assert_eq!(me["kcal_goal"], 1800);

    assert_eq!(send(&t.app, req("POST", "/api/logout", Some(&c), None)).await.0, StatusCode::NO_CONTENT);
    assert_eq!(send(&t.app, req("GET", "/api/me", Some(&c), None)).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn meal_lifecycle() {
    let t = setup().await;
    let c = login(&t.app, "mine", "pw-me-123").await;

    let (s, b, _) = send(&t.app, upload(&c, "2026-12-07")).await;
    assert_eq!(s, StatusCode::CREATED, "{}", String::from_utf8_lossy(&b));
    let meal = json_of(&b);
    let id = meal["id"].as_i64().unwrap();
    assert_eq!(meal["status"], "pending");

    let (s, b, _) = send(&t.app, req("GET", "/api/days/2026-12-07", Some(&c), None)).await;
    assert_eq!(s, StatusCode::OK);
    let day = json_of(&b);
    assert_eq!(day["meals"].as_array().unwrap().len(), 1);
    assert_eq!(day["total_kcal"], 0.0);

    let (s, b, h) = send(&t.app, req("GET", &format!("/api/meals/{id}/photo"), Some(&c), None)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b, JPEG);
    assert_eq!(h[header::CONTENT_TYPE], "image/jpeg");

    let patch = json!({
        "status": "confirmed",
        "board": {"x": 0.3, "y": 0.4, "rot": -8.0, "scale": 1.1},
        "items": [
            {"label": "해물파전", "grams": 300.0, "kcal": 620.0},
            {"label": "공깃밥", "grams": 210.0, "kcal": 310.0}
        ]
    });
    let (s, b, _) = send(&t.app, req("PATCH", &format!("/api/meals/{id}"), Some(&c), Some(patch))).await;
    assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));

    let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-07", Some(&c), None)).await;
    let day = json_of(&b);
    assert_eq!(day["total_kcal"], 930.0);
    let m = &day["meals"][0];
    assert_eq!(m["status"], "confirmed");
    assert_eq!(m["items"].as_array().unwrap().len(), 2);
    assert_eq!(m["board"]["rot"], -8.0);

    // replacing items replaces, not appends
    let patch = json!({"items": [{"label": "해물파전", "grams": 150.0, "kcal": 310.0}]});
    send(&t.app, req("PATCH", &format!("/api/meals/{id}"), Some(&c), Some(patch))).await;
    let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-07", Some(&c), None)).await;
    assert_eq!(json_of(&b)["total_kcal"], 310.0);

    let (s, _, _) = send(&t.app, req("DELETE", &format!("/api/meals/{id}"), Some(&c), None)).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-07", Some(&c), None)).await;
    assert!(json_of(&b)["meals"].as_array().unwrap().is_empty());
    let photos = std::fs::read_dir(t.data.join("photos")).unwrap().count();
    assert_eq!(photos, 0, "photo file must be removed with the meal");
}

#[tokio::test]
async fn strangers_cannot_touch_each_others_meals() {
    let t = setup().await;
    let me = login(&t.app, "mine", "pw-me-123").await;
    let st = login(&t.app, "stranger", "pw-stranger-123").await;
    let (_, b, _) = send(&t.app, upload(&me, "2026-12-07")).await;
    let id = json_of(&b)["id"].as_i64().unwrap();
    let my_id = json_of(&send(&t.app, req("GET", "/api/me", Some(&me), None)).await.1)["id"].as_i64().unwrap();

    for (m, uri, body) in [
        ("GET", format!("/api/meals/{id}/photo"), None),
        ("PATCH", format!("/api/meals/{id}"), Some(json!({"status": "confirmed"}))),
        ("DELETE", format!("/api/meals/{id}"), None),
        ("GET", format!("/api/days/2026-12-07?user={my_id}"), None),
        ("PUT", format!("/api/users/{my_id}/goal"), Some(json!({"kcal_goal": 900}))),
    ] {
        let (s, _, _) = send(&t.app, req(m, &uri, Some(&st), body)).await;
        assert_eq!(s, StatusCode::NOT_FOUND, "{m} {uri}");
    }
    assert_eq!(send(&t.app, upload_for(&st, "2026-12-07", Some(my_id))).await.0, StatusCode::NOT_FOUND);
    // Without ?user, a day shows only the caller's own meals.
    let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-07", Some(&st), None)).await;
    assert!(json_of(&b)["meals"].as_array().unwrap().is_empty());
    // The stranger has no friend.
    assert_eq!(me_of(&t.app, &st).await["friends"], json!([]));
}

#[tokio::test]
async fn paired_friend_can_do_everything() {
    let t = setup().await;
    let me = login(&t.app, "mine", "pw-me-123").await;
    let fr = login(&t.app, "friend", "pw-friend-123").await;
    let me_v = json_of(&send(&t.app, req("GET", "/api/me", Some(&me), None)).await.1);
    let fr_v = json_of(&send(&t.app, req("GET", "/api/me", Some(&fr), None)).await.1);
    let (my_id, fr_id) = (me_v["id"].as_i64().unwrap(), fr_v["id"].as_i64().unwrap());
    assert_eq!(me_v["friends"], json!([{"id": fr_id, "nickname": "friend", "kcal_goal": 1500}]));
    assert_eq!(fr_v["friends"][0]["id"], json!(my_id));

    // Friend adds a meal to my diary; it is mine, last touched by the friend.
    let (s, b, _) = send(&t.app, upload_for(&fr, "2026-12-07", Some(my_id))).await;
    assert_eq!(s, StatusCode::CREATED);
    let id = json_of(&b)["id"].as_i64().unwrap();
    let my_day = |c: String| {
        let app = t.app.clone();
        async move { json_of(&send(&app, req("GET", "/api/days/2026-12-07", Some(&c), None)).await.1) }
    };
    let d = my_day(me.clone()).await;
    assert_eq!(d["meals"][0]["id"], json!(id));
    assert_eq!(d["meals"][0]["updated_by"], json!(fr_id));

    // I edit it: updated_by follows the last editor.
    send(&t.app, req("PATCH", &format!("/api/meals/{id}"), Some(&me), Some(json!({"note": "mine"})))).await;
    assert_eq!(my_day(me.clone()).await["meals"][0]["updated_by"], json!(my_id));

    // Friend reads my day and photo, edits items, changes my goal, deletes.
    let (s, b, _) = send(&t.app, req("GET", &format!("/api/days/2026-12-07?user={my_id}"), Some(&fr), None)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(json_of(&b)["meals"][0]["id"], json!(id));
    assert_eq!(send(&t.app, req("GET", &format!("/api/meals/{id}/photo"), Some(&fr), None)).await.0, StatusCode::OK);
    let patch = json!({"status": "confirmed", "items": [{"label": "rice", "grams": 200.0, "kcal": 260.0}]});
    assert_eq!(send(&t.app, req("PATCH", &format!("/api/meals/{id}"), Some(&fr), Some(patch))).await.0, StatusCode::OK);
    let d = my_day(me.clone()).await;
    assert_eq!(d["total_kcal"], json!(260.0));
    assert_eq!(d["meals"][0]["updated_by"], json!(fr_id));

    let goal = |id: i64, v: i64| req("PUT", &format!("/api/users/{id}/goal"), Some(&fr), Some(json!({"kcal_goal": v})));
    assert_eq!(send(&t.app, goal(my_id, 1700)).await.0, StatusCode::NO_CONTENT);
    assert_eq!(json_of(&send(&t.app, req("GET", "/api/me", Some(&me), None)).await.1)["kcal_goal"], json!(1700));
    assert_eq!(send(&t.app, goal(fr_id, 0)).await.0, StatusCode::BAD_REQUEST);

    assert_eq!(send(&t.app, req("DELETE", &format!("/api/meals/{id}"), Some(&fr), None)).await.0, StatusCode::NO_CONTENT);
    assert!(my_day(me).await["meals"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn friends_react_strangers_cannot() {
    let t = setup().await;
    let me = login(&t.app, "mine", "pw-me-123").await;
    let fr = login(&t.app, "friend", "pw-friend-123").await;
    let st = login(&t.app, "stranger", "pw-stranger-123").await;
    let my_id = json_of(&send(&t.app, req("GET", "/api/me", Some(&me), None)).await.1)["id"].as_i64().unwrap();
    let fr_id = json_of(&send(&t.app, req("GET", "/api/me", Some(&fr), None)).await.1)["id"].as_i64().unwrap();
    let r = |c: &str, kind: &str| req("POST", "/api/reactions", Some(c), Some(json!({"to": my_id, "day": "2026-12-07", "kind": kind})));

    assert_eq!(send(&t.app, r(&fr, "poke")).await.0, StatusCode::CREATED);
    assert_eq!(send(&t.app, r(&fr, "cheer")).await.0, StatusCode::CREATED);
    assert_eq!(send(&t.app, r(&fr, "slap")).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(send(&t.app, r(&st, "poke")).await.0, StatusCode::NOT_FOUND);

    let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-07", Some(&me), None)).await;
    let kinds: Vec<_> = json_of(&b)["reactions"].as_array().unwrap().iter().map(|x| (x["from"].as_i64().unwrap(), x["kind"].clone())).collect();
    assert_eq!(kinds, vec![(fr_id, json!("poke")), (fr_id, json!("cheer"))]);
    let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-08", Some(&me), None)).await;
    assert!(json_of(&b)["reactions"].as_array().unwrap().is_empty(), "reactions belong to their day");
}

#[tokio::test]
async fn sign_up_in_the_app() {
    let t = setup().await;
    let (s, c) = signup(&t.app, "new_one", "  새 친구 ", "password-1").await;
    assert_eq!(s, StatusCode::CREATED);
    let me = me_of(&t.app, &c.unwrap()).await;
    assert_eq!((me["name"].clone(), me["nickname"].clone(), me["kcal_goal"].clone()), (json!("new_one"), json!("새 친구"), json!(1800)));
    let code = me["code"].as_str().unwrap();
    assert!(code.len() == 6 && code.bytes().all(|b| b"ABCDEFGHJKMNPQRSTUVWXYZ23456789".contains(&b)), "{code}");
    assert_eq!(me["friends"], json!([]));
    login(&t.app, "new_one", "password-1").await;

    assert_eq!(signup(&t.app, "new_one", "x", "password-1").await.0, StatusCode::CONFLICT);
    for (name, nick, pw) in [("Upper", "x", "password-1"), ("ab", "x", "password-1"), ("한글", "x", "password-1"), ("okname", " ", "password-1"), ("okname", "x", "short")] {
        assert_eq!(signup(&t.app, name, nick, pw).await, (StatusCode::BAD_REQUEST, None), "{name} {nick} {pw}");
    }
}

#[tokio::test]
async fn friend_requests_need_the_receivers_ok() {
    let t = setup().await;
    let st = login(&t.app, "stranger", "pw-stranger-123").await;
    let me = login(&t.app, "mine", "pw-me-123").await;
    let (my_code, my_id) = { let v = me_of(&t.app, &me).await; (v["code"].as_str().unwrap().to_string(), v["id"].as_i64().unwrap()) };
    let ask = |c: &str, code: &str| req("POST", "/api/friends/requests", Some(c), Some(json!({"code": code})));

    assert_eq!(send(&t.app, ask(&st, "ZZZZZZ")).await.0, StatusCode::NOT_FOUND);
    assert_eq!(send(&t.app, ask(&me, &my_code)).await.0, StatusCode::BAD_REQUEST);
    let fr = login(&t.app, "friend", "pw-friend-123").await;
    assert_eq!(send(&t.app, ask(&fr, &my_code)).await.0, StatusCode::CONFLICT, "already friends");

    // Codes are not case sensitive. Asking twice is refused.
    assert_eq!(send(&t.app, ask(&st, &my_code.to_lowercase())).await.0, StatusCode::CREATED);
    assert_eq!(send(&t.app, ask(&st, &my_code)).await.0, StatusCode::CONFLICT);
    let st_v = me_of(&t.app, &st).await;
    let st_id = st_v["id"].as_i64().unwrap();
    let rid = st_v["outgoing"][0]["id"].as_i64().unwrap();
    assert_eq!(st_v["outgoing"][0]["user"], json!({"id": my_id, "nickname": "mine"}));
    assert_eq!(me_of(&t.app, &me).await["incoming"], json!([{"id": rid, "user": {"id": st_id, "nickname": "stranger"}}]));

    // Pending is not friends yet; only the receiver can accept.
    assert_eq!(send(&t.app, req("GET", &format!("/api/days/2026-12-07?user={my_id}"), Some(&st), None)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(send(&t.app, req("POST", &format!("/api/friends/requests/{rid}/accept"), Some(&st), None)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(send(&t.app, req("POST", &format!("/api/friends/requests/{rid}/accept"), Some(&me), None)).await.0, StatusCode::NO_CONTENT);

    // Several friends at once.
    let friends: Vec<_> = me_of(&t.app, &me).await["friends"].as_array().unwrap().iter().map(|f| f["nickname"].clone()).collect();
    assert_eq!(friends, vec![json!("friend"), json!("stranger")]);
    assert_eq!(me_of(&t.app, &me).await["incoming"], json!([]));
    assert_eq!(send(&t.app, req("GET", &format!("/api/days/2026-12-07?user={my_id}"), Some(&st), None)).await.0, StatusCode::OK);

    // Either side can end it; access ends with it.
    assert_eq!(send(&t.app, req("DELETE", &format!("/api/friends/{my_id}"), Some(&st), None)).await.0, StatusCode::NO_CONTENT);
    assert_eq!(send(&t.app, req("DELETE", &format!("/api/friends/{my_id}"), Some(&st), None)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(send(&t.app, req("GET", &format!("/api/days/2026-12-07?user={my_id}"), Some(&st), None)).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn requests_can_be_declined_cancelled_or_met_halfway() {
    let t = setup().await;
    let me = login(&t.app, "mine", "pw-me-123").await;
    let st = login(&t.app, "stranger", "pw-stranger-123").await;
    let code_of = |v: &Value| v["code"].as_str().unwrap().to_string();
    let (my_code, st_code) = (code_of(&me_of(&t.app, &me).await), code_of(&me_of(&t.app, &st).await));
    let ask = |c: &str, code: &str| req("POST", "/api/friends/requests", Some(c), Some(json!({"code": code})));

    // Declined by the receiver, then cancelled by the sender.
    for who in [&me, &st] {
        assert_eq!(send(&t.app, ask(&st, &my_code)).await.0, StatusCode::CREATED);
        let rid = me_of(&t.app, &me).await["incoming"][0]["id"].as_i64().unwrap();
        assert_eq!(send(&t.app, req("DELETE", &format!("/api/friends/requests/{rid}"), Some(who), None)).await.0, StatusCode::NO_CONTENT);
        assert_eq!(me_of(&t.app, &me).await["incoming"], json!([]));
        assert_eq!(me_of(&t.app, &st).await["outgoing"], json!([]));
    }
    // Both asked each other: the second request settles it.
    assert_eq!(send(&t.app, ask(&st, &my_code)).await.0, StatusCode::CREATED);
    let (s, b, _) = send(&t.app, ask(&me, &st_code)).await;
    assert_eq!((s, json_of(&b)), (StatusCode::OK, json!({"status": "friends"})));
    assert_eq!(me_of(&t.app, &st).await["friends"].as_array().unwrap().len(), 1);
    assert_eq!(me_of(&t.app, &st).await["outgoing"], json!([]));
}

#[tokio::test]
async fn admin_resets_a_forgotten_password() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = calmate::Config { data_dir: dir.path().join("d"), web_dir: dir.path().join("w"), secure_cookie: false };
    let state = calmate::open(&cfg).unwrap();
    calmate::add_user(&state, "a", "password-123", 1800).unwrap_err(); // too short an id
    calmate::add_user(&state, "anna", "password-123", 1800).unwrap();
    calmate::add_user(&state, "bob", "password-123", 1800).unwrap();
    assert!(calmate::add_user(&state, "anna", "password-123", 1800).is_err());
    let app = calmate::router(state.clone());
    let (a, b) = (login(&app, "anna", "password-123").await, login(&app, "bob", "password-123").await);
    befriend(&app, &a, &b).await;
    let s = |x: &str| x.to_string();
    assert_eq!(calmate::users(&state).unwrap(), vec![(s("anna"), s("anna"), vec![s("bob")]), (s("bob"), s("bob"), vec![s("anna")])]);

    assert!(calmate::set_password(&state, "anna", "short").is_err());
    assert!(calmate::set_password(&state, "nobody", "new-password-1").is_err());
    calmate::set_password(&state, "anna", "new-password-1").unwrap();
    assert_eq!(send(&app, req("GET", "/api/me", Some(&a), None)).await.0, StatusCode::UNAUTHORIZED, "old sessions end");
    login(&app, "anna", "new-password-1").await;
}

#[test]
fn trial_database_moves_to_many_friends() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("d");
    std::fs::create_dir_all(&data).unwrap();
    {
        // The v1 schema's users table as the trial release created it.
        let db = rusqlite::Connection::open(data.join("calmate.db")).unwrap();
        db.execute_batch(
            "CREATE TABLE users(id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, password_hash TEXT NOT NULL,
               kcal_goal INTEGER NOT NULL, created_at INTEGER NOT NULL, friend_id INTEGER REFERENCES users(id) ON DELETE SET NULL);
             INSERT INTO users VALUES(1, '나', 'x', 1800, 0, 2), (2, '친구', 'x', 1500, 0, 1), (3, 'solo', 'x', 2000, 0, NULL);
             CREATE TABLE meals(id INTEGER PRIMARY KEY);
             CREATE TABLE meal_items(id INTEGER PRIMARY KEY, meal_id INTEGER NOT NULL, label TEXT NOT NULL);
             PRAGMA user_version=1;",
        )
        .unwrap();
    }
    let cfg = calmate::Config { data_dir: data.clone(), web_dir: dir.path().join("w"), secure_cookie: false };
    let state = calmate::open(&cfg).unwrap();
    let s = |x: &str| x.to_string();
    assert_eq!(
        calmate::users(&state).unwrap(),
        vec![(s("solo"), s("solo"), vec![]), (s("나"), s("나"), vec![s("친구")]), (s("친구"), s("친구"), vec![s("나")])]
    );
    drop(state);
    calmate::open(&cfg).unwrap(); // reopening is a no-op
}

#[tokio::test]
async fn push_subscriptions() {
    let t = setup().await;
    let me = login(&t.app, "mine", "pw-me-123").await;
    let (s, b, _) = send(&t.app, req("GET", "/api/push/key", Some(&me), None)).await;
    assert_eq!(s, StatusCode::OK);
    let key = json_of(&b)["key"].as_str().unwrap().to_string();
    assert_eq!(key.len(), 87, "65-byte uncompressed P-256 point, base64url");
    assert_eq!(send(&t.app, req("GET", "/api/push/key", None, None)).await.0, StatusCode::UNAUTHORIZED);

    let sub = |ep: &str| json!({"endpoint": ep, "keys": {"p256dh": "x", "auth": "y"}, "lang": "zh"});
    assert_eq!(send(&t.app, req("POST", "/api/push/subscribe", Some(&me), Some(sub("http://plain/x")))).await.0, StatusCode::BAD_REQUEST);
    for _ in 0..2 {
        assert_eq!(send(&t.app, req("POST", "/api/push/subscribe", Some(&me), Some(sub("https://push.example/abc")))).await.0, StatusCode::NO_CONTENT);
    }
    let unsub = json!({"endpoint": "https://push.example/abc"});
    assert_eq!(send(&t.app, req("POST", "/api/push/unsubscribe", Some(&me), Some(unsub))).await.0, StatusCode::NO_CONTENT);

    // The key pair survives a restart (else every phone's subscription breaks).
    let cfg = calmate::Config { data_dir: t.data.clone(), web_dir: t.web.clone(), secure_cookie: false };
    let app2 = calmate::router(calmate::open(&cfg).unwrap());
    let (_, b, _) = send(&app2, req("GET", "/api/push/key", Some(&me), None)).await;
    assert_eq!(json_of(&b)["key"], json!(key));
}

#[tokio::test]
async fn rejects_bad_input() {
    let t = setup().await;
    let c = login(&t.app, "mine", "pw-me-123").await;
    assert_eq!(send(&t.app, upload(&c, "2026-13-40")).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(send(&t.app, req("GET", "/api/days/yesterday", Some(&c), None)).await.0, StatusCode::BAD_REQUEST);
    let (s, _, _) = send(&t.app, req("PATCH", "/api/meals/1", Some(&c), Some(json!({"status": "eaten"})))).await;
    assert!(s == StatusCode::BAD_REQUEST || s == StatusCode::UNPROCESSABLE_ENTITY || s == StatusCode::NOT_FOUND, "{s}");
}

#[tokio::test]
async fn serves_pwa_with_spa_fallback() {
    let t = setup().await;
    for uri in ["/", "/friend/today"] {
        let (s, b, _) = send(&t.app, req("GET", uri, None, None)).await;
        assert_eq!(s, StatusCode::OK, "{uri}");
        assert!(String::from_utf8_lossy(&b).contains("calmate"), "{uri}");
    }
    assert_eq!(send(&t.app, req("GET", "/api/nope", None, None)).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn phone_made_sticker_is_kept_as_is() {
    let t = setup().await;
    let c = login(&t.app, "mine", "pw-me-123").await;
    let webp: &[u8] = b"RIFF\x10\0\0\0WEBPVP8L-fake-sticker";
    let (s, b, _) = send(&t.app, upload_with(&c, "2026-12-07", None, JPEG, Some(webp))).await;
    assert_eq!(s, StatusCode::CREATED);
    let id = json_of(&b)["id"].as_i64().unwrap();
    let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-07", Some(&c), None)).await;
    assert_eq!(json_of(&b)["meals"][0]["sticker"], json!(true));
    let (s, b, h) = send(&t.app, req("GET", &format!("/api/meals/{id}/sticker"), Some(&c), None)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h[header::CONTENT_TYPE], "image/webp");
    assert_eq!(b, webp);

    let (s, _, _) = send(&t.app, upload_with(&c, "2026-12-07", None, JPEG, Some(b"GIF89a"))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    assert_eq!(send(&t.app, req("DELETE", &format!("/api/meals/{id}"), Some(&c), None)).await.0, StatusCode::NO_CONTENT);
    assert_eq!(std::fs::read_dir(t.data.join("stickers")).unwrap().count(), 0, "sticker file must go with the meal");
}

/// A red dish on a light table, as a real JPEG.
fn dish_jpeg() -> Vec<u8> {
    let img = image::RgbImage::from_fn(640, 480, |x, y| {
        let (dx, dy) = (x as f32 - 320.0, y as f32 - 240.0);
        if dx * dx + dy * dy < 150.0 * 150.0 { image::Rgb([200, 40, 30]) } else { image::Rgb([235, 230, 220]) }
    });
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
    out.into_inner()
}

#[tokio::test(flavor = "multi_thread")]
async fn nas_cuts_out_when_phone_could_not() {
    let t = setup().await;
    let models = t.web.join("models");
    std::fs::create_dir_all(&models).unwrap();
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../web-src/public/models/u2netp.onnx"), models.join("u2netp.onnx")).unwrap();
    let c = login(&t.app, "mine", "pw-me-123").await;
    let (s, b, _) = send(&t.app, upload_with(&c, "2026-12-07", None, &dish_jpeg(), None)).await;
    assert_eq!(s, StatusCode::CREATED);
    let id = json_of(&b)["id"].as_i64().unwrap();

    let mut done = false;
    for _ in 0..120 {
        let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-07", Some(&c), None)).await;
        if json_of(&b)["meals"][0]["sticker"] == json!(true) {
            done = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    assert!(done, "NAS cutout did not finish in 30 s");
    let (s, b, h) = send(&t.app, req("GET", &format!("/api/meals/{id}/sticker"), Some(&c), None)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(h[header::CONTENT_TYPE], "image/webp");
    let st = image::load_from_memory(&b).unwrap().to_rgba8();
    assert!(st.width().max(st.height()) <= 512, "mobile-sized: {}x{}", st.width(), st.height());
    assert_eq!(st.get_pixel(0, 0)[3], 0, "corner is transparent");
    let mid = st.get_pixel(st.width() / 2, st.height() / 2);
    assert_eq!(mid[3], 255, "dish is opaque");
    assert!(mid[0] > 150 && mid[1] < 100, "dish keeps its colour: {mid:?}");
}

#[tokio::test]
async fn food_search_fills_in_one_serving() {
    let t = setup().await;
    let me = login(&t.app, "mine", "pw-me-123").await;
    let q = |s: &str| format!("/api/foods?q={}", s.bytes().map(|b| format!("%{b:02X}")).collect::<String>());

    let (s, _, _) = send(&t.app, req("GET", &q("김치찌개"), None, None)).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    let started = std::time::Instant::now();
    let (s, b, _) = send(&t.app, req("GET", &q("김치찌개"), Some(&me), None)).await;
    let took = started.elapsed();
    assert_eq!(s, StatusCode::OK);
    let foods = json_of(&b);
    let first = &foods[0];
    // Exact name first; home or restaurant food (measured, 61 kcal/100 g, 400 g serving).
    assert_eq!(first["name"], "김치찌개");
    assert!(first["maker"].is_null());
    assert_eq!(first["amount"], 400.0);
    assert_eq!(first["kcal"], 244.0);
    assert_eq!(first["sodium"], 1964.0); // 491 mg per 100 g
    assert_eq!(first["fiber"], 8.4);
    assert!(foods.as_array().unwrap().len() <= 20);
    eprintln!("food search took {took:?}");

    // Every word must match the name or the maker.
    let (_, b, _) = send(&t.app, req("GET", &q("파리바게뜨 감자빵"), Some(&me), None)).await;
    let hits = json_of(&b);
    assert!(!hits.as_array().unwrap().is_empty());
    assert!(hits.as_array().unwrap().iter().all(|f| f["maker"] == "파리바게뜨" && f["name"].as_str().unwrap().contains("감자빵")));

    let (_, b, _) = send(&t.app, req("GET", "/api/foods?q=%20", Some(&me), None)).await;
    assert_eq!(json_of(&b), json!([]));
}

#[tokio::test]
async fn water_weight_and_history() {
    let t = setup().await;
    let me = login(&t.app, "mine", "pw-me-123").await;
    let fr = login(&t.app, "friend", "pw-friend-123").await;
    let st = login(&t.app, "stranger", "pw-stranger-123").await;
    let my_id = me_of(&t.app, &me).await["id"].as_i64().unwrap();

    let put = |c: &str, day: &str, v: Value| req("PUT", &format!("/api/body/{day}"), Some(c), Some(v));
    let (s, b, _) = send(&t.app, put(&me, "2026-12-07", json!({"water_ml": 500}))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(json_of(&b), json!({"water_ml": 500, "weight": null}));
    // Weight alone keeps the water; 0 clears the weight.
    send(&t.app, put(&me, "2026-12-07", json!({"weight": 61.5}))).await;
    send(&t.app, put(&me, "2026-12-05", json!({"weight": 62.0}))).await;
    let (_, b, _) = send(&t.app, put(&me, "2026-12-05", json!({"weight": 0}))).await;
    assert_eq!(json_of(&b)["weight"], Value::Null);
    let (s, _, _) = send(&t.app, put(&me, "2026-12-07", json!({"water_ml": -1}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-07", Some(&me), None)).await;
    let day = json_of(&b);
    assert_eq!((day["water_ml"].clone(), day["weight"].clone()), (json!(500), json!(61.5)));

    // A meal with fiber, sugar and sodium.
    let (_, b, _) = send(&t.app, upload(&me, "2026-12-07")).await;
    let id = json_of(&b)["id"].as_i64().unwrap();
    let items = json!({"items": [{"label": "김치찌개", "grams": 400.0, "kcal": 244.0, "carb": 11.9, "protein": 15.1, "fat": 15.0,
                                   "fiber": 8.4, "sugar": 3.0, "sodium": 1964.0}]});
    send(&t.app, req("PATCH", &format!("/api/meals/{id}"), Some(&me), Some(items))).await;
    let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-07", Some(&me), None)).await;
    assert_eq!(json_of(&b)["meals"][0]["items"][0]["sodium"], 1964.0);

    let url = |u: i64| format!("/api/history?user={u}&from=2026-12-01&to=2026-12-31");
    let (s, b, _) = send(&t.app, req("GET", &url(my_id), Some(&fr), None)).await; // a friend may look
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        json_of(&b),
        json!([
            {"day": "2026-12-05", "kcal": 0, "carb": 0, "protein": 0, "fat": 0, "fiber": 0, "sugar": 0, "sodium": 0,
             "meals": 0, "water_ml": 0, "weight": null, "burned": 0},
            {"day": "2026-12-07", "kcal": 244.0, "carb": 11.9, "protein": 15.1, "fat": 15.0, "fiber": 8.4, "sugar": 3.0, "sodium": 1964.0,
             "meals": 1, "water_ml": 500, "weight": 61.5, "burned": 0},
        ])
    );
    let (s, _, _) = send(&t.app, req("GET", &url(my_id), Some(&st), None)).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _, _) = send(&t.app, req("GET", "/api/history?from=2026-12-31&to=2026-12-01", Some(&me), None)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // First and latest weight without the whole history.
    send(&t.app, put(&me, "2026-12-02", json!({"weight": 63.2}))).await;
    let (_, b, _) = send(&t.app, req("GET", "/api/weights", Some(&me), None)).await;
    assert_eq!(json_of(&b), json!({"first": 63.2, "last": 61.5}));
    let (_, b, _) = send(&t.app, req("GET", "/api/weights", Some(&fr), None)).await;
    assert_eq!(json_of(&b), json!({"first": null, "last": null}));
}

#[test]
fn version_3_database_gets_water_weight_and_more_nutrients() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = calmate::Config { data_dir: dir.path().join("d"), web_dir: dir.path().join("w"), secure_cookie: false };
    let state = calmate::open(&cfg).unwrap();
    calmate::add_user(&state, "anna", "pw-anna-123", 1800).unwrap();
    drop(state);
    {
        // Turn the fresh database back into what v3 looked like.
        let db = rusqlite::Connection::open(dir.path().join("d").join("calmate.db")).unwrap();
        db.execute_batch(
            "DROP TABLE exercises; ALTER TABLE users DROP COLUMN weight_goal; ALTER TABLE users DROP COLUMN fast_start;
             ALTER TABLE users DROP COLUMN fast_hours; ALTER TABLE users DROP COLUMN remind; ALTER TABLE users DROP COLUMN tz;
             DROP TABLE body_logs; ALTER TABLE meal_items DROP COLUMN fiber; ALTER TABLE meal_items DROP COLUMN sugar;
             ALTER TABLE meal_items DROP COLUMN sodium; DROP TABLE foods;
             DROP TABLE food_alias; ALTER TABLE meal_items DROP COLUMN ai_name;
             ALTER TABLE meals DROP COLUMN ai_tries; ALTER TABLE meals DROP COLUMN ai_taken; ALTER TABLE meals DROP COLUMN tip; ALTER TABLE meals DROP COLUMN tip_tries;
             CREATE TABLE foods(id INTEGER PRIMARY KEY, name TEXT NOT NULL, maker TEXT, unit TEXT NOT NULL, serving REAL,
               kcal REAL NOT NULL, carb REAL, protein REAL, fat REAL);
             INSERT INTO foods VALUES(1, 'old', NULL, 'g', NULL, 1, NULL, 1, NULL);
             PRAGMA user_version=3;",
        )
        .unwrap();
    }
    calmate::open(&cfg).unwrap();
    let db = rusqlite::Connection::open(dir.path().join("d").join("calmate.db")).unwrap();
    let v: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    let n: i64 = db.query_row("SELECT count(*) FROM foods WHERE sodium IS NOT NULL", [], |r| r.get(0)).unwrap();
    assert_eq!(v, 7);
    assert!(n > 10_000, "foods reloaded with sodium: {n}");
    db.execute("INSERT INTO body_logs(user_id, day, water_ml) VALUES(1, '2026-12-07', 250)", []).unwrap();
    db.prepare("SELECT fiber, sugar, sodium FROM meal_items").unwrap();
    assert_eq!(calmate::users(&calmate::open(&cfg).unwrap()).unwrap().len(), 1); // users kept
}

#[tokio::test]
async fn copy_a_meal() {
    let t = setup().await;
    let me = login(&t.app, "mine", "pw-me-123").await;
    let st = login(&t.app, "stranger", "pw-stranger-123").await;
    let (_, b, _) = send(&t.app, upload_with(&me, "2026-12-07", None, JPEG, Some(b"RIFF\x10\0\0\0WEBPVP8L-fake"))).await;
    let id = json_of(&b)["id"].as_i64().unwrap();
    let items = json!({"note": "또 먹음", "items": [{"label": "김밥", "grams": 230.0, "kcal": 420.0, "sodium": 900.0}]});
    send(&t.app, req("PATCH", &format!("/api/meals/{id}"), Some(&me), Some(items))).await;

    let (s, _, _) = send(&t.app, req("POST", &format!("/api/meals/{id}/copy"), Some(&st), None)).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, b, _) = send(&t.app, req("POST", &format!("/api/meals/{id}/copy"), Some(&me), None)).await;
    assert_eq!(s, StatusCode::CREATED);
    let copy = json_of(&b)["id"].as_i64().unwrap();

    let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-07", Some(&me), None)).await;
    let day = json_of(&b);
    assert_eq!(day["total_kcal"], 840.0);
    let m = day["meals"].as_array().unwrap().iter().find(|m| m["id"] == copy).unwrap().clone();
    assert_eq!((m["note"].as_str(), m["sticker"].as_bool(), m["items"][0]["sodium"].as_f64()), (Some("또 먹음"), Some(true), Some(900.0)));
    let (s, b, _) = send(&t.app, req("GET", &format!("/api/meals/{copy}/photo"), Some(&me), None)).await;
    assert_eq!((s, b.as_slice()), (StatusCode::OK, JPEG));
    let (s, _, _) = send(&t.app, req("GET", &format!("/api/meals/{copy}/sticker"), Some(&me), None)).await;
    assert_eq!(s, StatusCode::OK);
}

#[tokio::test]
async fn exercise_settings_and_reminders() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = calmate::Config { data_dir: dir.path().join("d"), web_dir: dir.path().join("w"), secure_cookie: false };
    let state = calmate::open(&cfg).unwrap();
    calmate::add_user(&state, "mine", "pw-me-123", 1800).unwrap();
    let app = calmate::router(state.clone());
    let me = login(&app, "mine", "pw-me-123").await;

    // 30 min running at 70 kg: 8 MET x 70 x 0.5 = 280 kcal; before any weight, 60 kg.
    let ex = |kind: &str, min: i64| req("POST", "/api/exercises", Some(&me), Some(json!({"day": "2026-12-08", "kind": kind, "minutes": min})));
    let (_, b, _) = send(&app, ex("walk", 60)).await;
    assert_eq!(json_of(&b)["kcal"], 210.0);
    send(&app, req("PUT", "/api/body/2026-12-07", Some(&me), Some(json!({"weight": 70.0})))).await;
    let (s, b, _) = send(&app, ex("run", 30)).await;
    assert_eq!((s, json_of(&b)["kcal"].clone()), (StatusCode::CREATED, json!(280.0)));
    let (s, _, _) = send(&app, ex("teleport", 30)).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (_, b, _) = send(&app, req("GET", "/api/days/2026-12-08", Some(&me), None)).await;
    let day = json_of(&b);
    assert_eq!((day["burned"].as_f64(), day["exercises"].as_array().unwrap().len()), (Some(490.0), 2));
    let id = day["exercises"][0]["id"].as_i64().unwrap();
    let (s, _, _) = send(&app, req("DELETE", &format!("/api/exercises/{id}"), Some(&me), None)).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (_, b, _) = send(&app, req("GET", "/api/history?from=2026-12-01&to=2026-12-31", Some(&me), None)).await;
    assert_eq!(json_of(&b)[1]["burned"], 280.0);

    let set = |v: Value| req("PUT", "/api/me/settings", Some(&me), Some(v));
    let (s, _, _) = send(&app, set(json!({"weight_goal": 65.5, "fast_hours": 16, "fast": true, "remind": true, "tz": 540}))).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let m = me_of(&app, &me).await;
    assert_eq!((m["weight_goal"].as_f64(), m["fast_hours"].as_i64(), m["remind"].as_bool()), (Some(65.5), Some(16), Some(true)));
    let start = m["fast_start"].as_i64().unwrap();
    let (s, _, _) = send(&app, set(json!({"fast_hours": 30}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // 2026-12-08 13:10 in Seoul (04:10 UTC): lunch is due, the fast not yet.
    let lunch = 1_796_688_000 + 4 * 3600 + 600;
    let due = |t| calmate::reminders(&state, t).unwrap();
    assert_eq!(due(lunch), vec![(1, "lunch:2026-12-08".to_string())]);
    assert!(due(lunch + 60).is_empty(), "sent once");
    assert_eq!(due(start + 16 * 3600), vec![(1, format!("fast:{start}"))]);
    // A logged dinner is not reminded.
    send(&app, upload(&me, "2026-12-08")).await; // lunch
    let dinner = 1_796_688_000 + 10 * 3600 + 35 * 60; // 19:35 KST
    assert_eq!(due(dinner), vec![(1, "dinner:2026-12-08".to_string())]);
    send(&app, set(json!({"fast": false}))).await;
    assert!(me_of(&app, &me).await["fast_start"].is_null());
}

fn as_worker(t: &T, method: &str, uri: &str, body: Option<Value>) -> Request<Body> {
    let mut r = req(method, uri, None, body);
    r.headers_mut().insert(header::AUTHORIZATION, t.worker.parse().unwrap());
    r
}

/// Makes every meal old enough for the worker (new ones settle for a few seconds).
fn settle(t: &T) {
    let db = rusqlite::Connection::open(t.data.join("calmate.db")).unwrap();
    db.execute("UPDATE meals SET created_at = created_at - 10", []).unwrap();
}

async fn food_id(t: &T, cookie: &str, name: &str) -> i64 {
    let (_, b, _) = send(&t.app, req("GET", &format!("/api/foods?q={}", urlencode(name)), Some(cookie), None)).await;
    let f = json_of(&b).as_array().unwrap().iter().find(|f| f["name"] == name && f["maker"].is_null()).cloned().unwrap();
    f["id"].as_i64().unwrap()
}

fn urlencode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[tokio::test]
async fn ai_worker_fills_pending_meals_and_learns_corrections() {
    let t = setup().await;
    let me = login(&t.app, "mine", "pw-me-123").await;
    // Users can't act as the worker, and a wrong token is refused.
    let (s, _, _) = send(&t.app, req("GET", "/api/worker/next", Some(&me), None)).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let mut bad = req("GET", "/api/worker/next", None, None);
    bad.headers_mut().insert(header::AUTHORIZATION, "Bearer nope".parse().unwrap());
    assert_eq!(send(&t.app, bad).await.0, StatusCode::UNAUTHORIZED);

    let (_, b, _) = send(&t.app, upload(&me, "2026-12-09")).await;
    let id = json_of(&b)["id"].as_i64().unwrap();
    // Not yet: the phone may still be sending items for it.
    assert_eq!(send(&t.app, as_worker(&t, "GET", "/api/worker/next", None)).await.0, StatusCode::NO_CONTENT);
    settle(&t);
    let (s, b, _) = send(&t.app, as_worker(&t, "GET", "/api/worker/next", None)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(json_of(&b)["id"], json!(id));
    // Taken: nobody else gets it while the lease runs.
    assert_eq!(send(&t.app, as_worker(&t, "GET", "/api/worker/next", None)).await.0, StatusCode::NO_CONTENT);
    let (s, b, _) = send(&t.app, as_worker(&t, "GET", &format!("/api/worker/photo/{id}"), None)).await;
    assert_eq!((s, b.as_slice()), (StatusCode::OK, JPEG));

    let found = json!({"id": id, "items": [
        {"name": "Kimchi Jjigae", "grams": 300, "kcal": 1},
        {"name": "White rice bowl", "grams": 210},
        {"name": "Mystery dish", "grams": 150, "kcal": 333},
    ]});
    let (s, b, _) = send(&t.app, as_worker(&t, "POST", "/api/worker/result", Some(found.clone()))).await;
    assert_eq!((s, json_of(&b)["applied"].clone()), (StatusCode::OK, json!(true)));
    let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-09", Some(&me), None)).await;
    let m = &json_of(&b)["meals"][0];
    assert_eq!(m["status"], "review");
    let items = m["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!((items[0]["label"].as_str(), items[0]["source"].as_str(), items[0]["ai_name"].as_str()), (Some("김치찌개"), Some("ai"), Some("Kimchi Jjigae")));
    assert!(items[0]["food_id"].is_i64() && items[0]["kcal"].as_f64().unwrap() > 50.0, "DB kcal, not the model's: {}", items[0]);
    assert!(items[0]["protein"].is_f64());
    assert_eq!(items[1]["label"], "쌀밥");
    assert_eq!(items[1]["grams"], json!(210.0));
    assert_eq!((items[2]["label"].as_str(), items[2]["kcal"].as_f64(), items[2]["food_id"].is_null()), (Some("Mystery dish"), Some(333.0), true));
    // A second answer for the same meal changes nothing.
    let (_, b, _) = send(&t.app, as_worker(&t, "POST", "/api/worker/result", Some(found))).await;
    assert_eq!(json_of(&b)["applied"], json!(false));

    // The user corrects the unknown dish; the next photo of it is matched.
    let jja = food_id(&t, &me, "짜장면").await;
    let mut fixed: Vec<Value> = items.clone();
    fixed[2] = json!({"label": "짜장면", "grams": 650, "kcal": 800, "food_id": jja, "ai_name": "Mystery dish"});
    let (s, _, _) = send(&t.app, req("PATCH", &format!("/api/meals/{id}"), Some(&me), Some(json!({"items": fixed, "status": "confirmed"})))).await;
    assert_eq!(s, StatusCode::OK);
    let (_, b, _) = send(&t.app, upload(&me, "2026-12-09")).await;
    let id2 = json_of(&b)["id"].as_i64().unwrap();
    settle(&t);
    let (_, b, _) = send(&t.app, as_worker(&t, "GET", "/api/worker/next", None)).await;
    assert_eq!(json_of(&b)["id"], json!(id2));
    let (_, b, _) = send(&t.app, as_worker(&t, "POST", "/api/worker/result", Some(json!({"id": id2, "items": [{"name": "mystery dishes", "grams": 500}]})))).await;
    assert_eq!(json_of(&b)["applied"], json!(true));
    let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-09", Some(&me), None)).await;
    let it = &json_of(&b)["meals"][1]["items"][0];
    assert_eq!((it["label"].as_str(), it["food_id"].as_i64()), (Some("짜장면"), Some(jja)));

    // A meal the user emptied by hand stays theirs: the AI doesn't refill it.
    let (_, b, _) = send(&t.app, upload(&me, "2026-12-09")).await;
    let mine = json_of(&b)["id"].as_i64().unwrap();
    let (s, _, _) = send(&t.app, req("PATCH", &format!("/api/meals/{mine}"), Some(&me), Some(json!({"items": [], "status": "pending"})))).await;
    assert_eq!(s, StatusCode::OK);
    settle(&t);
    assert_eq!(send(&t.app, as_worker(&t, "GET", "/api/worker/next", None)).await.0, StatusCode::NO_CONTENT);

    // Nothing found is not retried.
    let (_, b, _) = send(&t.app, upload(&me, "2026-12-09")).await;
    let id3 = json_of(&b)["id"].as_i64().unwrap();
    settle(&t);
    let (_, b, _) = send(&t.app, as_worker(&t, "GET", "/api/worker/next", None)).await;
    assert_eq!(json_of(&b)["id"], json!(id3));
    send(&t.app, as_worker(&t, "POST", "/api/worker/result", Some(json!({"id": id3, "items": []})))).await;
    settle(&t);
    let db = rusqlite::Connection::open(t.data.join("calmate.db")).unwrap();
    db.execute("UPDATE meals SET ai_taken = NULL", []).unwrap();
    assert_eq!(send(&t.app, as_worker(&t, "GET", "/api/worker/next", None)).await.0, StatusCode::NO_CONTENT);
    let (s, _, _) = send(&t.app, as_worker(&t, "POST", "/api/worker/result", Some(json!({"id": id3, "items": [{"name": "", "grams": 1}]})))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn worker_long_poll_wakes_for_a_new_meal() {
    let t = setup().await;
    let me = login(&t.app, "mine", "pw-me-123").await;
    let app = t.app.clone();
    let poll = tokio::spawn(async move {
        let started = std::time::Instant::now();
        let mut r = req("GET", "/api/worker/next?wait=20", None, None);
        r.headers_mut().insert(header::AUTHORIZATION, t.worker.parse().unwrap());
        let (s, b, _) = send(&app, r).await;
        (s, b, started.elapsed())
    });
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let (_, b, _) = send(&t.app, upload(&me, "2026-12-09")).await;
    let id = json_of(&b)["id"].as_i64().unwrap();
    let (s, b, took) = poll.await.unwrap();
    assert_eq!(s, StatusCode::OK);
    assert_eq!(json_of(&b)["id"], json!(id));
    assert!(took.as_secs() < 10, "woken after the settle time, not at the timeout: {took:?}");
}

#[tokio::test]
async fn live_events_reach_owner_and_friends_only() {
    let t = setup().await;
    let me = login(&t.app, "mine", "pw-me-123").await;
    let fr = login(&t.app, "friend", "pw-friend-123").await;
    let st = login(&t.app, "stranger", "pw-stranger-123").await;
    let open = |c: &str| t.app.clone().oneshot(req("GET", "/api/events", Some(c), None));
    let (mine, strangers) = (open(&me).await.unwrap(), open(&st).await.unwrap());
    assert_eq!(mine.headers()[header::CONTENT_TYPE], "text/event-stream");
    let fid = me_of(&t.app, &fr).await["id"].as_i64().unwrap();
    let (s, _, _) = send(&t.app, req("PUT", "/api/body/2026-12-09", Some(&fr), Some(json!({"water_ml": 250})))).await;
    assert_eq!(s, StatusCode::OK);
    let wait = std::time::Duration::from_secs(2);
    let mut body = mine.into_body();
    let frame = tokio::time::timeout(wait, body.frame()).await.expect("friend's change arrives").unwrap().unwrap();
    let text = String::from_utf8(frame.into_data().unwrap().to_vec()).unwrap();
    assert_eq!(text, format!("data: {fid}\n\n"));
    let mut other = strangers.into_body();
    assert!(tokio::time::timeout(std::time::Duration::from_millis(300), other.frame()).await.is_err(), "strangers hear nothing");
}

#[tokio::test]
async fn private_dish_files_load_and_reach_signed_in_users_only() {
    let dir = tempfile::tempdir().unwrap();
    let (data, web) = (dir.path().join("data"), dir.path().join("web"));
    let ai = data.join("ai");
    std::fs::create_dir_all(&ai).unwrap();
    std::fs::create_dir_all(&web).unwrap();
    std::fs::write(web.join("index.html"), "calmate").unwrap();
    std::fs::write(ai.join("foods-extra.tsv"), "# header\n1000001\t토마토 달걀볶음 番茄炒蛋\t\tg\t250\t95\t5\t6\t6\t\t\t300\test\n").unwrap();
    std::fs::write(ai.join("aliases-extra.tsv"), "tomato scrambled eggs\t토마토 달걀볶음 番茄炒蛋\n").unwrap();
    std::fs::write(ai.join("dishes.json"), r#"{"labels":[{"zh":"番茄炒蛋","food":1000001}]}"#).unwrap();
    std::fs::write(ai.join("text.bin"), [0u8; 1024]).unwrap();
    let cfg = calmate::Config { data_dir: data.clone(), web_dir: web, secure_cookie: false };
    let state = calmate::open(&cfg).unwrap();
    calmate::add_user(&state, "mine", "pw-me-123", 1800).unwrap();
    let app = calmate::router(state);
    let me = login(&app, "mine", "pw-me-123").await;

    let (s, b, _) = send(&app, req("GET", "/api/ai/dishes", Some(&me), None)).await;
    assert_eq!(s, StatusCode::OK);
    let food = &json_of(&b)["labels"][0]["food"];
    assert_eq!((food["id"].as_i64(), food["kcal"].as_f64(), food["amount"].as_f64()), (Some(1000001), Some(238.0), Some(250.0)));
    let (s, b, _) = send(&app, req("GET", "/api/ai/files/text.bin", Some(&me), None)).await;
    assert_eq!((s, b.len()), (StatusCode::OK, 1024));
    assert_eq!(send(&app, req("GET", "/api/ai/files/text.bin", None, None)).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(send(&app, req("GET", "/api/ai/files/dishes.json", Some(&me), None)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(send(&app, req("GET", "/api/ai/files/..%2Fcalmate.db", Some(&me), None)).await.0, StatusCode::NOT_FOUND);
    // The dish is searchable, and the English alias reaches it.
    let (_, b, _) = send(&app, req("GET", &format!("/api/foods?q={}", urlencode("番茄炒蛋")), Some(&me), None)).await;
    assert_eq!(json_of(&b)[0]["id"], json!(1000001));
    let db = rusqlite::Connection::open(data.join("calmate.db")).unwrap();
    let n: i64 = db.query_row("SELECT count(*) FROM food_alias WHERE food_id = 1000001", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 2);
}

#[tokio::test]
async fn my_foods_and_what_to_eat() {
    let t = setup().await;
    let me = login(&t.app, "mine", "pw-me-123").await;
    let (kimchi, rice) = (food_id(&t, &me, "김치찌개").await, food_id(&t, &me, "비빔밥").await);
    for f in [kimchi, rice, kimchi] {
        let (_, b, _) = send(&t.app, upload(&me, "2026-12-09")).await;
        let id = json_of(&b)["id"].as_i64().unwrap();
        let items = json!({"items": [{"label": "x", "grams": 100.0, "kcal": 100.0, "food_id": f}]});
        send(&t.app, req("PATCH", &format!("/api/meals/{id}"), Some(&me), Some(items))).await;
    }
    let (_, b, _) = send(&t.app, req("GET", "/api/foods/mine", Some(&me), None)).await;
    let ids: Vec<i64> = json_of(&b).as_array().unwrap().iter().map(|f| f["id"].as_i64().unwrap()).collect();
    assert_eq!(ids, [kimchi, rice], "most often first");
    // Someone else's meals are not mine.
    let fr = login(&t.app, "friend", "pw-friend-123").await;
    let (_, b, _) = send(&t.app, req("GET", "/api/foods/mine", Some(&fr), None)).await;
    assert_eq!(json_of(&b), json!([]));

    let (_, b, _) = send(&t.app, req("GET", "/api/foods/suggest?kcal=600&protein=40", Some(&me), None)).await;
    let foods = json_of(&b);
    let foods = foods.as_array().unwrap();
    assert_eq!(foods.len(), 6);
    for f in foods {
        let k = f["kcal"].as_f64().unwrap();
        assert!(f["maker"].is_null() && (200.0..=541.0).contains(&k), "{f}");
    }
    let (_, b, _) = send(&t.app, req("GET", "/api/foods/suggest?kcal=80", Some(&me), None)).await;
    assert_eq!(json_of(&b), json!([]), "nothing fits");
}

#[tokio::test]
async fn laptop_writes_one_tip_per_named_meal() {
    let t = setup().await;
    let me = login(&t.app, "mine", "pw-me-123").await;
    assert_eq!(send(&t.app, req("GET", "/api/worker/tip", Some(&me), None)).await.0, StatusCode::UNAUTHORIZED);
    let (_, b, _) = send(&t.app, upload(&me, "2026-12-09")).await;
    let id = json_of(&b)["id"].as_i64().unwrap();
    // An unnamed meal is the photo worker's job, not a tip.
    assert_eq!(send(&t.app, as_worker(&t, "GET", "/api/worker/tip", None)).await.0, StatusCode::NO_CONTENT);
    let items = json!({"status": "confirmed", "items": [{"label": "김치찌개", "grams": 400.0, "kcal": 244.0, "sodium": 1964.0}]});
    send(&t.app, req("PATCH", &format!("/api/meals/{id}"), Some(&me), Some(items.clone()))).await;

    let (s, b, _) = send(&t.app, as_worker(&t, "GET", "/api/worker/tip", None)).await;
    assert_eq!(s, StatusCode::OK);
    let job = json_of(&b);
    assert_eq!(job["id"], id);
    assert_eq!(job["items"][0]["label"], "김치찌개");
    assert_eq!(job["items"][0]["sodium"], 1964.0);
    let bad = as_worker(&t, "POST", "/api/worker/tip", Some(json!({"id": id, "ko": "", "zh": "汤少喝"})));
    assert_eq!(send(&t.app, bad).await.0, StatusCode::BAD_REQUEST);
    let ok = as_worker(&t, "POST", "/api/worker/tip", Some(json!({"id": id, "ko": "국물은 조금 남겨요", "zh": "汤少喝一点"})));
    assert_eq!(json_of(&send(&t.app, ok).await.1)["applied"], true);
    let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-09", Some(&me), None)).await;
    assert_eq!(json_of(&b)["meals"][0]["tip"], json!({"ko": "국물은 조금 남겨요", "zh": "汤少喝一点"}));
    // Done: nothing more to write.
    assert_eq!(send(&t.app, as_worker(&t, "GET", "/api/worker/tip", None)).await.0, StatusCode::NO_CONTENT);

    // Changing what was eaten drops the tip, and the meal is offered again.
    send(&t.app, req("PATCH", &format!("/api/meals/{id}"), Some(&me), Some(items))).await;
    let (_, b, _) = send(&t.app, req("GET", "/api/days/2026-12-09", Some(&me), None)).await;
    assert!(json_of(&b)["meals"][0]["tip"].is_null());
    assert_eq!(send(&t.app, as_worker(&t, "GET", "/api/worker/tip", None)).await.0, StatusCode::OK);
}

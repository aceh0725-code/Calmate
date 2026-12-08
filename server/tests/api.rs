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
}

fn setup() -> T {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let web = dir.path().join("web");
    std::fs::create_dir_all(&web).unwrap();
    std::fs::write(web.join("index.html"), "<!doctype html>calmate").unwrap();
    let cfg = calmate::Config { data_dir: data.clone(), web_dir: web.clone(), secure_cookie: false };
    let state = calmate::open(&cfg).unwrap();
    calmate::add_user(&state, "me", "pw-me-123", 1800).unwrap();
    calmate::add_user(&state, "friend", "pw-friend-123", 1500).unwrap();
    calmate::add_user(&state, "stranger", "pw-stranger-123", 2000).unwrap();
    calmate::pair(&state, "me", "friend").unwrap();
    T { app: calmate::router(state), _dir: dir, data, web }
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
    let t = setup();
    assert_eq!(send(&t.app, req("GET", "/api/health", None, None)).await.0, StatusCode::OK);
    assert_eq!(send(&t.app, req("GET", "/api/me", None, None)).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(send(&t.app, req("GET", "/api/me", Some("sid=bogus"), None)).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn login_me_logout() {
    let t = setup();
    let (s, _, _) = send(&t.app, req("POST", "/api/login", None, Some(json!({"name": "me", "password": "wrong"})))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _, _) = send(&t.app, req("POST", "/api/login", None, Some(json!({"name": "nobody", "password": "x"})))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    let c = login(&t.app, "me", "pw-me-123").await;
    let (s, b, _) = send(&t.app, req("GET", "/api/me", Some(&c), None)).await;
    assert_eq!(s, StatusCode::OK);
    let me = json_of(&b);
    assert_eq!(me["name"], "me");
    assert_eq!(me["kcal_goal"], 1800);

    assert_eq!(send(&t.app, req("POST", "/api/logout", Some(&c), None)).await.0, StatusCode::NO_CONTENT);
    assert_eq!(send(&t.app, req("GET", "/api/me", Some(&c), None)).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn meal_lifecycle() {
    let t = setup();
    let c = login(&t.app, "me", "pw-me-123").await;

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
    let t = setup();
    let me = login(&t.app, "me", "pw-me-123").await;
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
    let (_, b, _) = send(&t.app, req("GET", "/api/me", Some(&st), None)).await;
    assert!(json_of(&b)["friend"].is_null());
}

#[tokio::test]
async fn paired_friend_can_do_everything() {
    let t = setup();
    let me = login(&t.app, "me", "pw-me-123").await;
    let fr = login(&t.app, "friend", "pw-friend-123").await;
    let me_v = json_of(&send(&t.app, req("GET", "/api/me", Some(&me), None)).await.1);
    let fr_v = json_of(&send(&t.app, req("GET", "/api/me", Some(&fr), None)).await.1);
    let (my_id, fr_id) = (me_v["id"].as_i64().unwrap(), fr_v["id"].as_i64().unwrap());
    assert_eq!(me_v["friend"], json!({"id": fr_id, "name": "friend", "kcal_goal": 1500}));
    assert_eq!(fr_v["friend"]["id"], json!(my_id));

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
    let t = setup();
    let me = login(&t.app, "me", "pw-me-123").await;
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

#[test]
fn pair_replaces_previous_partner() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = calmate::Config { data_dir: dir.path().join("d"), web_dir: dir.path().join("w"), secure_cookie: false };
    let state = calmate::open(&cfg).unwrap();
    for n in ["a", "b", "c"] {
        calmate::add_user(&state, n, "password-123", 1800).unwrap();
    }
    calmate::pair(&state, "a", "b").unwrap();
    calmate::pair(&state, "a", "c").unwrap();
    assert!(calmate::pair(&state, "a", "a").is_err());
    assert!(calmate::pair(&state, "a", "nobody").is_err());
    let friends = calmate::friends(&state).unwrap();
    let s = |x: &str| x.to_string();
    assert_eq!(friends, vec![(s("a"), Some(s("c"))), (s("b"), None), (s("c"), Some(s("a")))]);
}

#[tokio::test]
async fn rejects_bad_input() {
    let t = setup();
    let c = login(&t.app, "me", "pw-me-123").await;
    assert_eq!(send(&t.app, upload(&c, "2026-13-40")).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(send(&t.app, req("GET", "/api/days/yesterday", Some(&c), None)).await.0, StatusCode::BAD_REQUEST);
    let (s, _, _) = send(&t.app, req("PATCH", "/api/meals/1", Some(&c), Some(json!({"status": "eaten"})))).await;
    assert!(s == StatusCode::BAD_REQUEST || s == StatusCode::UNPROCESSABLE_ENTITY || s == StatusCode::NOT_FOUND, "{s}");
}

#[tokio::test]
async fn serves_pwa_with_spa_fallback() {
    let t = setup();
    for uri in ["/", "/friend/today"] {
        let (s, b, _) = send(&t.app, req("GET", uri, None, None)).await;
        assert_eq!(s, StatusCode::OK, "{uri}");
        assert!(String::from_utf8_lossy(&b).contains("calmate"), "{uri}");
    }
    assert_eq!(send(&t.app, req("GET", "/api/nope", None, None)).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn phone_made_sticker_is_kept_as_is() {
    let t = setup();
    let c = login(&t.app, "me", "pw-me-123").await;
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
    let t = setup();
    let models = t.web.join("models");
    std::fs::create_dir_all(&models).unwrap();
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../web-src/public/models/u2netp.onnx"), models.join("u2netp.onnx")).unwrap();
    let c = login(&t.app, "me", "pw-me-123").await;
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

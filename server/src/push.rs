//! Web Push (RFC 8030/8291/8292): phones subscribe through the service worker,
//! and the server sends friend requests, reactions and diary changes. Free:
//! the browser vendor's push service delivers (FCM for Chrome, Apple for iOS).

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use base64ct::{Base64UrlUnpadded, Encoding as _};
use serde::Deserialize;
use serde_json::{Value, json};
use web_push_native::jwt_simple::algorithms::{ECDSAP256PublicKeyLike as _, ES256KeyPair};
use web_push_native::{Auth, WebPushBuilder, p256};

use crate::auth::User;
use crate::{ApiError, AppState, now};

/// Push services want a contact in the VAPID token; this project's page, not a person.
const CONTACT: &str = "https://github.com/aceh0725-code/Calmate";

pub(crate) struct Vapid {
    key: ES256KeyPair,
    /// Uncompressed P-256 public key, base64url: the browser's `applicationServerKey`.
    public: String,
}

impl Vapid {
    /// Reads the private key from `path`, or makes one on first run.
    /// Changing it would silently break every existing subscription.
    pub(crate) fn load_or_create(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let key = match std::fs::read(path) {
            Ok(raw) => ES256KeyPair::from_bytes(&raw)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let key = ES256KeyPair::generate();
                std::fs::write(path, key.to_bytes())?;
                key
            }
            Err(e) => return Err(e.into()),
        };
        let public = Base64UrlUnpadded::encode_string(&key.public_key().public_key().to_bytes_uncompressed());
        Ok(Vapid { key, public })
    }
}

pub(crate) async fn key(State(st): State<AppState>, _: User) -> Json<Value> {
    Json(json!({ "key": st.0.vapid.public }))
}

#[derive(Deserialize)]
pub(crate) struct Keys {
    p256dh: String,
    auth: String,
}

#[derive(Deserialize)]
pub(crate) struct Subscription {
    endpoint: String,
    keys: Keys,
    /// UI language of that phone, so notifications match it.
    lang: String,
}

pub(crate) async fn subscribe(State(st): State<AppState>, User(uid): User, Json(s): Json<Subscription>) -> Result<StatusCode, ApiError> {
    if !s.endpoint.starts_with("https://") || s.endpoint.parse::<axum::http::Uri>().is_err() {
        return Err(ApiError::BadRequest("endpoint must be an https URL"));
    }
    let lang = if s.lang == "zh" { "zh" } else { "ko" };
    // A phone moves to whoever signs in on it last.
    st.db().execute(
        "INSERT INTO push_subs(endpoint, user_id, p256dh, auth, lang, created_at) VALUES(?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(endpoint) DO UPDATE SET user_id = ?2, p256dh = ?3, auth = ?4, lang = ?5",
        (&s.endpoint, uid, &s.keys.p256dh, &s.keys.auth, lang, now()),
    )?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub(crate) struct Unsubscribe {
    endpoint: String,
}

pub(crate) async fn unsubscribe(State(st): State<AppState>, User(uid): User, Json(u): Json<Unsubscribe>) -> Result<StatusCode, ApiError> {
    st.db().execute("DELETE FROM push_subs WHERE endpoint = ?1 AND user_id = ?2", (&u.endpoint, uid))?;
    Ok(StatusCode::NO_CONTENT)
}

/// What happened, from the receiver's point of view.
pub(crate) enum Note<'a> {
    Request { from: &'a str },
    Accepted { by: &'a str },
    Reaction { from: &'a str, kind: &'a str },
    /// A friend added, changed or deleted a meal in the receiver's diary.
    Meal { by: &'a str },
    /// Nothing logged yet for this meal (`breakfast`, `lunch`, `dinner`).
    Remind { meal: &'a str },
    /// The fasting window is over.
    FastDone { hours: i64 },
}

impl Note<'_> {
    /// (topic, seconds in which repeats are dropped). Uploading a meal is a POST
    /// and then a PATCH; one notification is enough.
    fn topic(&self) -> (&'static str, i64) {
        match self {
            Note::Request { .. } => ("request", 0),
            Note::Accepted { .. } => ("accepted", 0),
            Note::Reaction { .. } => ("reaction", 0),
            Note::Meal { .. } => ("meal", 60),
            Note::Remind { .. } => ("remind", 0),
            Note::FastDone { .. } => ("fast", 0),
        }
    }

    /// (title, body, app route to open).
    fn text(&self, lang: &str) -> (String, String, &'static str) {
        let zh = lang == "zh";
        match *self {
            Note::Request { from } => if zh {
                ("好友申请".into(), format!("{from}想和你成为好友"), "#/friends")
            } else {
                ("친구 요청".into(), format!("{from}님이 친구가 되고 싶어 해요"), "#/friends")
            },
            Note::Accepted { by } => if zh {
                ("已成为好友".into(), format!("现在和{by}一起啦"), "#/friend")
            } else {
                ("친구가 됐어요".into(), format!("이제 {by}님과 함께해요"), "#/friend")
            },
            Note::Reaction { from, kind } => {
                let label = reaction_label(kind, zh);
                if zh { (from.into(), format!("给你发了「{label}」"), "#/friend") } else { (from.into(), format!("'{label}'을(를) 보냈어요"), "#/friend") }
            }
            Note::Meal { by } => if zh {
                ("饮食记录".into(), format!("{by}修改了你的饮食记录"), "#/")
            } else {
                ("식단 기록".into(), format!("{by}님이 내 식단을 고쳤어요"), "#/")
            },
            Note::Remind { meal } => {
                let (ko, cn) = match meal { "breakfast" => ("아침", "早餐"), "lunch" => ("점심", "午餐"), _ => ("저녁", "晚餐") };
                if zh {
                    (format!("{cn}吃了吗？"), format!("拍一下{cn}，贴到今天的本子上吧"), "#/capture")
                } else {
                    (format!("{ko} 먹었어요?"), format!("{ko}을 찍어서 오늘 기록에 붙여 보세요"), "#/capture")
                }
            }
            Note::FastDone { hours } => if zh {
                ("断食完成".into(), format!("{hours}小时断食完成啦，辛苦了！"), "#/")
            } else {
                ("단식 완료".into(), format!("{hours}시간 단식을 마쳤어요. 수고했어요!"), "#/")
            },
        }
    }
}

/// Same words as the app (`rx.*` in web-src/src/i18n.svelte.ts).
fn reaction_label(kind: &str, zh: bool) -> &'static str {
    match (kind, zh) {
        ("cheer", false) => "잘했어",
        ("brag", false) => "메뉴 자랑",
        ("hungry", false) => "배고파",
        ("date", false) => "같이 먹자",
        ("over", false) => "초과 경고",
        ("poke", false) => "콕 찌르기",
        ("cheer", true) => "真棒",
        ("brag", true) => "晒一晒",
        ("hungry", true) => "饿了",
        ("date", true) => "一起吃",
        ("over", true) => "超标了",
        ("poke", true) => "戳一戳",
        _ => "",
    }
}

/// Sends `note` to every phone `to` has subscribed, in the background.
/// Failures are logged; subscriptions the push service has dropped are removed.
pub(crate) fn notify(st: &AppState, to: i64, note: Note) {
    let (topic, window) = note.topic();
    let t = now();
    if window > 0 {
        let mut last = st.0.pushed.lock().unwrap_or_else(|e| e.into_inner());
        if last.get(&(to, topic)).is_some_and(|&l| t - l < window) {
            return;
        }
        last.insert((to, topic), t);
    }
    let subs = st
        .db()
        .prepare_cached("SELECT endpoint, p256dh, auth, lang FROM push_subs WHERE user_id = ?1")
        .and_then(|mut q| q.query_map([to], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?.collect::<Result<Vec<_>, _>>());
    let subs = match subs {
        Ok(s) if !s.is_empty() => s,
        Ok(_) => return,
        Err(e) => return eprintln!("push: {e}"),
    };
    let msgs: Vec<_> = subs
        .into_iter()
        .map(|(endpoint, p256dh, auth, lang)| {
            let (title, body, url) = note.text(&lang);
            (endpoint, p256dh, auth, json!({ "title": title, "body": body, "url": url, "tag": topic }).to_string())
        })
        .collect();
    let st = st.clone();
    tokio::task::spawn_blocking(move || {
        for (endpoint, p256dh, auth, payload) in msgs {
            match send(&st, &endpoint, &p256dh, &auth, payload) {
                Ok(()) => {}
                Err(Gone) => {
                    let _ = st.db().execute("DELETE FROM push_subs WHERE endpoint = ?1", [&endpoint]);
                }
            }
        }
    });
}

/// The subscription is dead (bad keys, or the push service answered 404/410).
struct Gone;

/// The encrypted, VAPID-signed request for one subscription. Bad keys mean a dead subscription.
fn build(vapid: &Vapid, endpoint: &str, p256dh: &str, auth: &str, payload: String) -> Result<http::Request<Vec<u8>>, Gone> {
    let parts = (|| -> Result<_, Box<dyn std::error::Error>> {
        let public = p256::PublicKey::from_sec1_bytes(&Base64UrlUnpadded::decode_vec(p256dh)?)?;
        let auth = Auth::try_from(&*Base64UrlUnpadded::decode_vec(auth)?)?;
        Ok((endpoint.parse()?, public, auth))
    })();
    let (uri, public, auth) = parts.map_err(|_| Gone)?;
    // Default 12 h: both the message TTL and the VAPID token lifetime (RFC 8292 allows up to 24 h).
    WebPushBuilder::new(uri, public, auth).with_vapid(&vapid.key, CONTACT).build(payload).map_err(|_| Gone)
}

fn send(st: &AppState, endpoint: &str, p256dh: &str, auth: &str, payload: String) -> Result<(), Gone> {
    let req = build(&st.0.vapid, endpoint, p256dh, auth, payload)?;
    match agent().run(req) {
        Ok(_) => Ok(()),
        Err(ureq::Error::StatusCode(404 | 410)) => Err(Gone),
        Err(e) => {
            eprintln!("push to {}: {e}", endpoint.split('/').take(3).collect::<Vec<_>>().join("/"));
            Ok(())
        }
    }
}

/// HTTPS client with bundled CA roots (the image has no system certificates)
/// and rustls on ring (no C toolchain beyond what musl builds already need).
fn agent() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| {
        // ring lacks post-quantum key exchange (hence the deprecation); push payloads
        // are end-to-end encrypted anyway, and aws-lc would need cmake in the image.
        #[allow(deprecated)]
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        ureq::Agent::config_builder().tls_config(tls).timeout_global(Some(Duration::from_secs(15))).build().into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use web_push_native::jwt_simple::prelude::{NoCustomClaims, VerificationOptions};
    use web_push_native::p256::elliptic_curve::Generate as _;

    /// What a phone would do with our request: check the VAPID token, then decrypt.
    #[test]
    fn phone_can_verify_and_decrypt() {
        let dir = tempfile::tempdir().unwrap();
        let vapid = Vapid::load_or_create(&dir.path().join("vapid.key")).unwrap();
        let ua_secret = p256::SecretKey::generate();
        let ua_auth = [7u8; 16];
        let p256dh = Base64UrlUnpadded::encode_string(&ua_secret.public_key().to_sec1_bytes());
        let auth = Base64UrlUnpadded::encode_string(&ua_auth);
        let endpoint = "https://fcm.googleapis.com/fcm/send/abc:def";

        let req = build(&vapid, endpoint, &p256dh, &auth, r#"{"title":"친구 요청"}"#.into()).ok().unwrap();
        assert_eq!(req.headers()["content-encoding"], "aes128gcm");
        let authz = req.headers()["authorization"].to_str().unwrap();
        let (token, key) = authz.strip_prefix("vapid t=").unwrap().split_once(", k=").unwrap();
        assert_eq!(key, vapid.public, "k= is the key the browser subscribed with");
        let opts = VerificationOptions { allowed_audiences: Some(["https://fcm.googleapis.com".to_string()].into()), ..Default::default() };
        let claims = vapid.key.public_key().verify_token::<NoCustomClaims>(token, Some(opts)).unwrap();
        assert_eq!(claims.subject.as_deref(), Some(CONTACT));

        let body = web_push_native::decrypt(req.into_body(), &ua_secret, &Auth::try_from(&ua_auth[..]).unwrap()).unwrap();
        assert_eq!(String::from_utf8(body).unwrap(), r#"{"title":"친구 요청"}"#);

        assert!(build(&vapid, endpoint, "not-a-key", &auth, "x".into()).is_err());
    }

    /// Network: TLS to a real push service works with the bundled roots.
    /// A made-up subscription must come back as an HTTP error, not a TLS one.
    #[test]
    #[ignore]
    fn reaches_fcm() {
        let dir = tempfile::tempdir().unwrap();
        let vapid = Vapid::load_or_create(&dir.path().join("vapid.key")).unwrap();
        let ua = p256::SecretKey::generate();
        let p256dh = Base64UrlUnpadded::encode_string(&ua.public_key().to_sec1_bytes());
        let req = build(&vapid, "https://fcm.googleapis.com/fcm/send/calmate-test", &p256dh, "BwcHBwcHBwcHBwcHBwcHBw", "x".into()).ok().unwrap();
        match agent().run(req) {
            Err(ureq::Error::StatusCode(c)) => assert!((400..500).contains(&c), "{c}"),
            other => panic!("{other:?}"),
        }
    }
}

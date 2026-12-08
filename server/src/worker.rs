//! `calmate worker`: runs on the laptop, not the NAS. It long-polls the server
//! for meals to recognise, starts llama-server (Qwen3-VL) only when there is
//! work, asks it what dishes the photo shows and posts the answer back. The
//! model is stopped again after a few idle minutes so it holds no memory.

use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64ct::{Base64, Encoding as _};
use serde_json::{Value, json};

const PORT: u16 = 8099;
/// Stop llama-server after this long without work.
const IDLE: Duration = Duration::from_secs(300);

const PROMPT: &str = "List each dish, side dish and drink in this photo, one per line, as:
name | grams | kcal
Use whole dish names in English (e.g. seafood pancake, jjajangmyeon), not ingredients. \
grams is the amount in the photo and kcal your estimate for that amount. \
Name each dish only once; group similar small side dishes into one line. \
Skip water, empty plates and sauces. At most 12 lines and nothing else.";

pub struct Config {
    /// The Calmate server, e.g. `http://nas:8080`.
    pub server: String,
    /// Contents of the server's `worker.token`.
    pub token: String,
    pub llama: String,
    pub model: String,
    pub mmproj: String,
    pub threads: String,
}

struct Llama {
    child: Child,
    last: Instant,
}

/// Runs until killed. Network and model errors are logged and retried.
pub fn run(cfg: Config) -> ! {
    let agent = agent();
    let mut llama: Option<Llama> = None;
    let auth = format!("Bearer {}", cfg.token);
    let server = cfg.server.trim_end_matches('/');
    println!("calmate worker: polling {server}");
    loop {
        let next = agent.get(format!("{server}/api/worker/next?wait=30")).header("authorization", &auth).call();
        let id = match next {
            Ok(mut r) if r.status() == 200 => r.body_mut().read_to_string().ok().and_then(|b| serde_json::from_str::<Value>(&b).ok()).and_then(|v| v["id"].as_i64()),
            Ok(_) => None,
            Err(e) => {
                eprintln!("server: {e}");
                std::thread::sleep(Duration::from_secs(15));
                None
            }
        };
        let Some(id) = id else {
            if llama.as_ref().is_some_and(|l| l.last.elapsed() > IDLE) {
                stop(&mut llama);
                println!("idle: model stopped");
            }
            continue;
        };
        let started = Instant::now();
        match recognise(&agent, &cfg, server, &auth, id, &mut llama) {
            Ok(n) => println!("meal {id}: {n} dishes in {:.0}s", started.elapsed().as_secs_f32()),
            // No answer posted: the server hands the meal out again later.
            Err(e) => eprintln!("meal {id}: {e}"),
        }
        if let Some(l) = &mut llama {
            l.last = Instant::now();
        }
    }
}

fn recognise(agent: &ureq::Agent, cfg: &Config, server: &str, auth: &str, id: i64, llama: &mut Option<Llama>) -> Result<usize, Box<dyn std::error::Error>> {
    let mut res = agent.get(format!("{server}/api/worker/photo/{id}")).header("authorization", auth).call()?;
    let photo = res.body_mut().with_config().limit(20 << 20).read_to_vec()?;
    start(cfg, llama, agent)?;
    let body = json!({
        "messages": [{"role": "user", "content": [
            {"type": "image_url", "image_url": {"url": format!("data:image/jpeg;base64,{}", Base64::encode_string(&photo))}},
            {"type": "text", "text": PROMPT},
        ]}],
        "temperature": 0.1, "max_tokens": 300, "repeat_penalty": 1.15, "repeat_last_n": 256,
    });
    let answer = agent
        .post(format!("http://127.0.0.1:{PORT}/v1/chat/completions"))
        .header("content-type", "application/json")
        .send(body.to_string());
    let answer = match answer {
        Ok(mut r) => r.body_mut().read_to_string()?,
        Err(e) => {
            stop(llama); // a crashed or stuck model starts fresh next time
            return Err(e.into());
        }
    };
    let text = serde_json::from_str::<Value>(&answer)?["choices"][0]["message"]["content"].as_str().unwrap_or("").to_string();
    let items = parse(&text);
    let n = items.len();
    agent
        .post(format!("{server}/api/worker/result"))
        .header("authorization", auth)
        .header("content-type", "application/json")
        .send(json!({ "id": id, "items": items }).to_string())?;
    Ok(n)
}

/// `name | grams | kcal` lines → items. Anything else the model adds is skipped.
fn parse(text: &str) -> Vec<Value> {
    let mut seen = Vec::<String>::new();
    let mut out = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('|').map(str::trim).collect();
        if f.len() < 2 {
            continue;
        }
        let name = f[0].trim_start_matches(|c: char| c == '-' || c == '*' || c == '.' || c.is_ascii_digit() || c.is_whitespace()).trim();
        let key = name.to_lowercase();
        if name.is_empty() || name.len() > 80 || key == "name" || key == "people" || key.contains("water") || seen.contains(&key) {
            continue;
        }
        let Some(grams) = number(f[1]).filter(|g| (1.0..=5000.0).contains(g)) else { continue };
        seen.push(key);
        out.push(json!({ "name": name, "grams": grams, "kcal": f.get(2).and_then(|k| number(k)) }));
        if out.len() == 12 {
            break;
        }
    }
    out
}

/// The first number in "about 350 g" / "375ml" / "1,200".
fn number(s: &str) -> Option<f64> {
    let s = s.replace(',', "");
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let end = s[start..].find(|c: char| !c.is_ascii_digit() && c != '.').map_or(s.len(), |e| start + e);
    s[start..end].parse().ok()
}

fn start(cfg: &Config, llama: &mut Option<Llama>, agent: &ureq::Agent) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(l) = llama {
        if l.child.try_wait()?.is_none() {
            return Ok(());
        }
        *llama = None; // it exited on its own
    }
    println!("starting model");
    let child = Command::new(&cfg.llama)
        .args(["-m", &cfg.model, "--mmproj", &cfg.mmproj, "-c", "8192", "--port", &PORT.to_string(), "--host", "127.0.0.1"])
        .args(["-np", "1", "-t", &cfg.threads, "--image-max-tokens", "256"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot run {}: {e}", cfg.llama))?;
    *llama = Some(Llama { child, last: Instant::now() });
    let since = Instant::now();
    while since.elapsed() < Duration::from_secs(180) {
        if let Ok(mut r) = agent.get(format!("http://127.0.0.1:{PORT}/health")).call() {
            if r.body_mut().read_to_string().is_ok_and(|b| b.contains("ok")) {
                return Ok(());
            }
        }
        if llama.as_mut().is_some_and(|l| l.child.try_wait().ok().flatten().is_some()) {
            *llama = None;
            return Err("llama-server exited while loading".into());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    stop(llama);
    Err("llama-server did not become ready in 3 minutes".into())
}

fn stop(llama: &mut Option<Llama>) {
    if let Some(mut l) = llama.take() {
        let _ = l.child.kill();
        let _ = l.child.wait();
    }
}

fn agent() -> ureq::Agent {
    #[allow(deprecated)]
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    // Long-poll holds 30 s and a photo can take minutes on a cold model.
    ureq::Agent::config_builder().tls_config(tls).timeout_global(Some(Duration::from_secs(600))).build().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_model_lines() {
        let out = parse(
            "name | grams | kcal\n1. Seafood pancake | 450g | about 1,100\n- Kimchi | 80 g\nWater cup | 200 | 0\n\
             Kimchi | 60 | 10\nSoju | 375ml | 500\nPeople | 2\nThe photo shows a table.",
        );
        assert_eq!(
            out,
            vec![
                json!({"name": "Seafood pancake", "grams": 450.0, "kcal": 1100.0}),
                json!({"name": "Kimchi", "grams": 80.0, "kcal": null}),
                json!({"name": "Soju", "grams": 375.0, "kcal": 500.0}),
            ]
        );
    }
}

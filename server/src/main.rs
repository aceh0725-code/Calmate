use std::path::PathBuf;

const USAGE: &str = "usage:
  calmate serve                      (env: CALMATE_DATA=./data CALMATE_WEB=./web CALMATE_BIND=0.0.0.0:8080 CALMATE_SECURE_COOKIE=1)
  calmate adduser <name> <kcal_goal> (password is read from stdin)
  calmate pair <name1> <name2>       (makes them friends; a previous partner of either is unpaired)
  calmate version";

fn config() -> calmate::Config {
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
    calmate::Config {
        data_dir: PathBuf::from(env("CALMATE_DATA", "./data")),
        web_dir: PathBuf::from(env("CALMATE_WEB", "./web")),
        secure_cookie: env("CALMATE_SECURE_COOKIE", "1") != "0",
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["serve"] => serve(),
        ["adduser", name, goal] => {
            let goal: i64 = goal.parse().map_err(|_| "kcal_goal must be a number")?;
            let mut pw = String::new();
            std::io::stdin().read_line(&mut pw)?;
            let pw = pw.trim_end_matches(['\r', '\n']);
            if pw.len() < 8 {
                return Err("password must be at least 8 characters".into());
            }
            calmate::add_user(&calmate::open(&config())?, name, pw, goal)?;
            println!("added user {name}");
            Ok(())
        }
        ["pair", a, b] => {
            let state = calmate::open(&config())?;
            calmate::pair(&state, a, b)?;
            for (u, f) in calmate::friends(&state)? {
                println!("{u} -> {}", f.as_deref().unwrap_or("-"));
            }
            Ok(())
        }
        ["version"] => {
            println!("calmate {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}

fn serve() -> Result<(), Box<dyn std::error::Error>> {
    // Two users: two worker threads are plenty and keep the footprint small.
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).max_blocking_threads(4).enable_all().build()?;
    rt.block_on(async {
        let state = calmate::open(&config())?;
        let bind = std::env::var("CALMATE_BIND").unwrap_or_else(|_| "0.0.0.0:8080".into());
        let listener = tokio::net::TcpListener::bind(&bind).await?;
        println!("calmate {} listening on {bind}", env!("CARGO_PKG_VERSION"));
        axum::serve(listener, calmate::router(state))
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await?;
        Ok(())
    })
}

use std::path::PathBuf;

const USAGE: &str = "usage:
  calmate serve                      (env: CALMATE_DATA=./data CALMATE_WEB=./web CALMATE_BIND=0.0.0.0:8080 CALMATE_SECURE_COOKIE=1)
  calmate adduser <id> <kcal_goal>   (password is read from stdin; people can also sign up in the app)
  calmate passwd <id>                (resets a forgotten password, read from stdin)
  calmate users                      (lists login ids, nicknames and friends)
  calmate worker-token               (prints the secret the AI worker needs)
  calmate worker                     (laptop AI worker; env: CALMATE_SERVER, CALMATE_WORKER_TOKEN,
                                      CALMATE_LLAMA=llama-server, CALMATE_MODEL, CALMATE_MMPROJ, CALMATE_THREADS=8)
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
            calmate::add_user(&calmate::open(&config())?, name, &read_password()?, goal)?;
            println!("added user {name}");
            Ok(())
        }
        ["passwd", name] => {
            calmate::set_password(&calmate::open(&config())?, name, &read_password()?)?;
            println!("password of {name} changed; signed out everywhere");
            Ok(())
        }
        ["users"] => {
            for (name, nick, friends) in calmate::users(&calmate::open(&config())?)? {
                println!("{name}\t{nick}\t{}", if friends.is_empty() { "-".into() } else { friends.join(", ") });
            }
            Ok(())
        }
        ["worker-token"] => {
            println!("{}", calmate::worker_token(&calmate::open(&config())?));
            Ok(())
        }
        ["worker"] => {
            let need = |k: &str| std::env::var(k).map_err(|_| format!("{k} is not set"));
            let or = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
            calmate::worker::run(calmate::worker::Config {
                server: need("CALMATE_SERVER")?,
                token: need("CALMATE_WORKER_TOKEN")?,
                llama: or("CALMATE_LLAMA", "llama-server"),
                model: need("CALMATE_MODEL")?,
                mmproj: need("CALMATE_MMPROJ")?,
                threads: or("CALMATE_THREADS", "8"),
            })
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

fn read_password() -> std::io::Result<String> {
    let mut pw = String::new();
    std::io::stdin().read_line(&mut pw)?;
    Ok(pw.trim_end_matches(['\r', '\n']).to_string())
}

fn serve() -> Result<(), Box<dyn std::error::Error>> {
    // Two users: two worker threads are plenty and keep the footprint small.
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).max_blocking_threads(4).enable_all().build()?;
    rt.block_on(async {
        let state = calmate::open(&config())?;
        let bind = std::env::var("CALMATE_BIND").unwrap_or_else(|_| "0.0.0.0:8080".into());
        let listener = tokio::net::TcpListener::bind(&bind).await?;
        println!("calmate {} listening on {bind}", env!("CARGO_PKG_VERSION"));
        calmate::spawn_reminders(state.clone());
        axum::serve(listener, calmate::router(state))
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await?;
        Ok(())
    })
}

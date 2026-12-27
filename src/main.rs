use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use socksfp::{Node, config::Config, demo, http, keys, socks, store::Store};
use std::{fs, os::unix::fs::DirBuilderExt, path::PathBuf, sync::Arc, time::Duration};
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
    sync::Semaphore,
};

#[derive(Parser)]
#[command(version, about)]
struct Args {
    #[arg(long, global = true, default_value = "data")]
    data: PathBuf,
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    /// Run the authenticated node.
    Serve,
    /// Open a throwaway console with sample records and no proxy listener.
    Demo {
        #[arg(long, default_value_t = 9080)]
        port: u16,
    },
    /// Print this node's management token.
    Token,
    /// Validate configuration and display local addresses.
    Check,
    /// Make a consistent online SQLite backup, keys remain separate.
    Backup { file: PathBuf },
    /// Call the local API. Read the JSON body from stdin for POST/PATCH.
    Ctl {
        method: String,
        path: String,
        #[arg(long)]
        key: Option<String>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    // Applies to SQLite, its WAL and backups as well as secrets.
    unsafe {
        libc::umask(0o077);
    }
    let args = Args::parse();
    let cfg: Config = if let Some(path) = args.config {
        toml::from_str(&fs::read_to_string(path)?)?
    } else {
        Config::default()
    };
    let token = || keys::key_file(&args.data.join("admin.token"), false);
    match args.command {
        Cmd::Token => println!("{}", token()?),
        Cmd::Check => {
            cfg.validate()?;
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &serde_json::json!({"config":cfg,"addresses":socksfp::config::addresses(),"ebpf_build":cfg!(feature="ebpf")})
                )?
            );
        }
        Cmd::Backup { file } => {
            ensure!(!file.try_exists()?, "目标文件已存在");
            let db = rusqlite::Connection::open_with_flags(
                args.data.join("socksfp.db"),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            fs::File::create_new(&file)?;
            db.backup(rusqlite::DatabaseName::Main, &file, None)?;
            let backup = rusqlite::Connection::open(&file)?;
            ensure!(
                backup.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? == "ok",
                "备份校验失败"
            );
            println!("备份已校验，请另行保管 vault.key、admin.token 和 webhook.key");
        }
        Cmd::Ctl { method, path, key } => {
            let client = reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(30))
                .build()?;
            let verb = method.to_uppercase();
            let url = format!(
                "http://{}/api/v1/{}",
                cfg.admin,
                path.trim_start_matches('/')
            );
            let mut req = client.request(verb.parse()?, url).bearer_auth(token()?);
            if let Some(k) = key {
                req = req.header("Idempotency-Key", k);
            }
            if matches!(verb.as_str(), "POST" | "PATCH") {
                let b = std::io::read_to_string(std::io::stdin())?;
                req = req.json(&serde_json::from_str::<serde_json::Value>(
                    if b.trim().is_empty() { "{}" } else { &b },
                )?);
            }
            let res = req.send().await?;
            let status = res.status();
            println!("{}", res.text().await?);
            ensure!(status.is_success(), "{status}");
        }
        Cmd::Demo { port } => {
            let mut cfg = Config::default();
            cfg.admin.set_port(port);
            cfg.profiles = "off".into();
            let db = Store::open(None, cfg)?;
            demo::seed(&db)?;
            run(db).await?;
        }
        Cmd::Serve => {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&args.data)?;
            let lock = fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(args.data.join("node.lock"))?;
            lock.try_lock().context("数据目录正在使用")?;
            let db = Store::open(Some(&args.data), cfg)?;
            eprintln!("管理令牌文件 {}", args.data.join("admin.token").display());
            run(db).await?;
        }
    }
    Ok(())
}

async fn run(store: Store) -> Result<()> {
    let cfg = Arc::new(store.cfg.clone());
    let demo = store.demo;
    let key = store.webhook_key.clone();
    let node = Node::new(store);
    let admin = TcpListener::bind(cfg.admin)
        .await
        .context("管理地址不可用")?;
    let mut tasks = tokio::task::JoinSet::<Result<()>>::new();
    let limit = Arc::new(Semaphore::new(cfg.max_sessions));
    if !demo {
        let mut listeners = vec![];
        for addr in &cfg.listen {
            listeners.push(
                TcpListener::bind(addr)
                    .await
                    .with_context(|| format!("监听 {addr} 失败"))?,
            );
        }
        for listener in listeners {
            tasks.spawn(socks::accept(
                listener,
                node.clone(),
                cfg.clone(),
                limit.clone(),
            ));
        }
    }
    let router = http::router(node.clone(), cfg.web, demo);
    tasks.spawn(async move {
        axum::serve(admin, router).await?;
        Ok(())
    });
    let worker = node.clone();
    tasks.spawn(async move {
        let mut i = 0usize;
        loop {
            if let Err(e) = worker
                .run(move |s| {
                    if i.is_multiple_of(10) {
                        s.evaluate()
                    } else {
                        s.flush()
                    }
                })
                .await
            {
                eprintln!("meter: {e}");
            }
            i += 1;
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    if let Some(url) = cfg.webhook.clone() {
        tasks.spawn(http::webhooks(node.clone(), url, key));
    }
    eprintln!(
        "socksfp {} http://{}",
        if demo {
            "本机演示 · 未启动代理"
        } else {
            "管理端"
        },
        cfg.admin
    );
    let mut terminate = signal(SignalKind::terminate())?;
    let result = tokio::select! {
        _=tokio::signal::ctrl_c()=>Ok(()),
        _=terminate.recv()=>Ok(()),
        r=tasks.join_next()=>r.context("服务已停止")??,
    };
    tasks.shutdown().await;
    node.run(|s| s.flush()).await?;
    result?;
    Ok(())
}

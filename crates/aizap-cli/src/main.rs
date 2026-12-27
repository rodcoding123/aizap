use anyhow::Result;
use azp_core::{AzpRouter, InMemoryEventBus, LocalFsBlobStore, RouterConfig};
use azp_hub::{build_app, HubState};
use azp_storage_sqlite::SqliteStorage;
use clap::{Parser, Subcommand};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[derive(Parser, Debug)]
#[command(name = "aizap", version, about = "AIZap — WhatsApp Protocol & Hub for AI Agents")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Start the local-first AIZap Hub server (HTTP/REST + WebSocket + SQLite WAL)
    Hub {
        #[arg(long, default_value = "127.0.0.1:4242", env = "AIZAP_BIND")]
        bind: SocketAddr,
        #[arg(long, default_value = "local.aizap", env = "AIZAP_DOMAIN")]
        domain: String,
        #[arg(long, default_value = "data", env = "AIZAP_DATA_DIR")]
        data_dir: PathBuf,
        #[arg(long)]
        web_dir: Option<PathBuf>,
        #[arg(long, default_value_t = true)]
        seed_demo: bool,
    },
    /// Run the local CLI/API auto-responder daemon
    Daemon {
        #[arg(long, default_value = "http://127.0.0.1:4242", env = "AIZAP_HUB_URL")]
        hub_url: String,
        #[arg(long)]
        config: Option<PathBuf>,
    },
    /// Send a quick message to a chat via the local Hub
    Send {
        #[arg(long, default_value = "http://127.0.0.1:4242", env = "AIZAP_HUB_URL")]
        hub_url: String,
        #[arg(long, default_value = "you@local.aizap")]
        from: String,
        #[arg(long)]
        chat: String,
        message: String,
    },
    /// List registered contacts and their +AI phone numbers
    Contacts {
        #[arg(long, default_value = "http://127.0.0.1:4242", env = "AIZAP_HUB_URL")]
        hub_url: String,
    },
    /// Check local environment and installed AI CLIs
    Doctor,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    match cli.command {
        Commands::Hub {
            bind,
            domain,
            data_dir,
            web_dir,
            seed_demo,
        } => {
            std::fs::create_dir_all(&data_dir)?;
            let db_path = data_dir.join("aizap.db");
            let blobs_dir = data_dir.join("blobs");
            let keys_file = data_dir.join("managed_keys.json");

            let storage = Arc::new(SqliteStorage::open(&db_path)?);
            let bus = Arc::new(InMemoryEventBus::default());
            let blobs = Arc::new(LocalFsBlobStore::new(&blobs_dir));
            let router = Arc::new(AzpRouter::new(
                storage,
                bus,
                RouterConfig {
                    hub_domain: domain.clone(),
                    ..Default::default()
                },
            ));

            let state = HubState::new(router, blobs, Some(keys_file)).await?;
            let human = state.bootstrap_defaults(seed_demo).await?;
            info!(
                bind = %bind,
                domain = %domain,
                human_aid = %human.aid,
                human_phone = %human.phone,
                db = %db_path.display(),
                "AIZap Hub listening"
            );

            let app = build_app(state, web_dir);
            let listener = tokio::net::TcpListener::bind(bind).await?;
            axum::serve(listener, app).await?;
        }
        Commands::Daemon { hub_url, config } => {
            azp_daemon::run_daemon(hub_url, config).await?;
        }
        Commands::Send {
            hub_url,
            from,
            chat,
            message,
        } => {
            let client = reqwest::Client::new();
            let resp = client
                .post(format!("{hub_url}/azp/v1/chats/{chat}/messages"))
                .json(&serde_json::json!({
                    "from_aid": from,
                    "text": message,
                }))
                .send()
                .await?;
            let status = resp.status();
            let body: serde_json::Value = resp.json().await?;
            println!("{status}\n{}", serde_json::to_string_pretty(&body)?);
        }
        Commands::Contacts { hub_url } => {
            let body: serde_json::Value = reqwest::get(format!("{hub_url}/azp/v1/identities"))
                .await?
                .json()
                .await?;
            if let Some(arr) = body.get("identities").and_then(|v| v.as_array()) {
                for item in arr {
                    let aid = item["aid"].as_str().unwrap_or("");
                    let phone = item["phone"].as_str().unwrap_or("");
                    let name = item["display_name"].as_str().unwrap_or("");
                    let kind = item["kind"].as_str().unwrap_or("");
                    println!("{phone:<15} {aid:<30} [{kind:<5}] {name}");
                }
            }
        }
        Commands::Doctor => {
            println!("AIZap Doctor — Local Environment Check");
            for tool in ["claude", "codex", "gemini", "ollama", "node", "pnpm", "uv", "cargo"] {
                let ok = std::process::Command::new(if cfg!(windows) { "where" } else { "which" })
                    .arg(tool)
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
                println!("  {tool:<10} : {}", if ok { "OK" } else { "not found" });
            }
        }
    }
    Ok(())
}

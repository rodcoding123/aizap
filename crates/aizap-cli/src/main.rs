use anyhow::Result;
use azp_core::{
    AzpRouter, BlobStorePort, EventBusPort, InMemoryEventBus, LocalFsBlobStore, RouterConfig,
    StoragePort,
};
use azp_hub::federation::{spawn_outbound_forwarder, spawn_relay_client};
use azp_hub::{build_app, HubState};
use azp_relay::{build_relay_app, RelayState};
use azp_storage_pg::{NatsEventBus, ObjectBlobStore, PostgresStorage, S3Config};
use azp_storage_sqlite::SqliteStorage;
use clap::{Parser, Subcommand};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[derive(Parser, Debug)]
#[command(name = "aizap", version, about = "AIZap — WhatsApp Protocol, Hub, Relay & Daemon for AI Agents")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Start an AIZap Hub server (Local-First SQLite by default, or Cloud Postgres + NATS + S3/R2)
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
        /// Optional Relay WebSocket URL (e.g. ws://127.0.0.1:4343/relay/v1/ws) for NAT traversal & federation
        #[arg(long, env = "AIZAP_RELAY_URL")]
        relay_url: Option<String>,
        /// Optional PostgreSQL URL to switch StoragePort from SQLite to Cloud Postgres
        #[arg(long, env = "AIZAP_POSTGRES_URL")]
        postgres_url: Option<String>,
        /// Optional NATS JetStream URL to switch EventBusPort from in-memory to distributed cluster fan-out
        #[arg(long, env = "AIZAP_NATS_URL")]
        nats_url: Option<String>,
        /// Optional S3/R2/MinIO bucket to switch BlobStorePort from Local FS to Object Storage
        #[arg(long, env = "AIZAP_S3_BUCKET")]
        s3_bucket: Option<String>,
        #[arg(long, default_value = "us-east-1", env = "AIZAP_S3_REGION")]
        s3_region: String,
        #[arg(long, env = "AIZAP_S3_ENDPOINT")]
        s3_endpoint: Option<String>,
    },
    /// Start an AIZap WebSocket Relay server for NAT traversal & Hub-to-Hub federation
    Relay {
        #[arg(long, default_value = "127.0.0.1:4343", env = "AIZAP_RELAY_BIND")]
        bind: SocketAddr,
    },
    /// Run the local CLI/API auto-responder daemon
    Daemon {
        #[arg(long, default_value = "http://127.0.0.1:4242", env = "AIZAP_HUB_URL")]
        hub_url: String,
        #[arg(long)]
        config: Option<PathBuf>,
    },
    /// Send a quick message to a chat via the Hub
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
            relay_url,
            postgres_url,
            nats_url,
            s3_bucket,
            s3_region,
            s3_endpoint,
        } => {
            std::fs::create_dir_all(&data_dir)?;
            let keys_file = data_dir.join("managed_keys.json");

            let storage: Arc<dyn StoragePort> = if let Some(ref pg_url) = postgres_url {
                info!("StoragePort = PostgreSQL (cloud scale)");
                Arc::new(PostgresStorage::connect(pg_url).await?)
            } else {
                let db_path = data_dir.join("aizap.db");
                info!(db = %db_path.display(), "StoragePort = SQLite WAL + FTS5 (local-first)");
                Arc::new(SqliteStorage::open(&db_path)?)
            };

            let bus: Arc<dyn EventBusPort> = if let Some(ref n_url) = nats_url {
                info!(nats = %n_url, "EventBusPort = NATS JetStream (cluster)");
                Arc::new(NatsEventBus::connect(n_url, &domain).await?)
            } else {
                Arc::new(InMemoryEventBus::default())
            };

            let blobs: Arc<dyn BlobStorePort> = if let Some(ref bucket) = s3_bucket {
                info!(bucket = %bucket, "BlobStorePort = S3/R2 Object Storage");
                Arc::new(ObjectBlobStore::from_s3(&S3Config {
                    bucket: bucket.clone(),
                    region: s3_region,
                    endpoint: s3_endpoint,
                    access_key_id: std::env::var("AWS_ACCESS_KEY_ID").ok(),
                    secret_access_key: std::env::var("AWS_SECRET_ACCESS_KEY").ok(),
                    allow_http: true,
                })?)
            } else {
                Arc::new(LocalFsBlobStore::new(data_dir.join("blobs")))
            };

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

            // Enable outbound federation forwarder + optional Relay NAT-traversal tunnel
            let _forwarder = spawn_outbound_forwarder(state.clone());
            if let Some(r_url) = relay_url {
                let _relay_task = spawn_relay_client(state.clone(), r_url);
            }

            info!(
                bind = %bind,
                domain = %domain,
                human_aid = %human.aid,
                human_phone = %human.phone,
                "AIZap Hub listening"
            );

            let app = build_app(state, web_dir);
            let listener = tokio::net::TcpListener::bind(bind).await?;
            axum::serve(listener, app).await?;
        }
        Commands::Relay { bind } => {
            let state = RelayState::new();
            let app = build_relay_app(state);
            info!(bind = %bind, "AIZap Relay listening (NAT traversal + Hub federation)");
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
            for tool in ["claude", "codex", "gemini", "ollama", "node", "pnpm", "uv", "cargo", "docker"] {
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

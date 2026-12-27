use anyhow::Result;
use azp_bridge_telegram::{run_telegram_bridge, TelegramBridgeConfig};
use azp_core::{
    AzpRouter, BlobStorePort, EventBusPort, InMemoryEventBus, LocalFsBlobStore, RouterConfig,
    StoragePort,
};
use azp_hub::federation::{spawn_outbound_forwarder, spawn_relay_client};
use azp_hub::{build_app, HubState};
use azp_protocol::AgentKeypair;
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
#[command(name = "aizap", version, about = "AIZap — Open Messaging Protocol, Hub, Relay, Bridge & Daemon for AI Agents")]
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
        /// Optional Bearer access token required when exposing Hub over Cloudflare Tunnel / Tailscale / Internet
        #[arg(long, env = "AIZAP_AUTH_TOKEN")]
        auth_token: Option<String>,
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
    /// Run the local Super-Daemon v2 (streaming CLIs, --resume sessions, auto-diff, multi-provider APIs)
    Daemon {
        #[arg(long, default_value = "http://127.0.0.1:4242", env = "AIZAP_HUB_URL")]
        hub_url: String,
        #[arg(long)]
        config: Option<PathBuf>,
        #[arg(long, env = "AIZAP_AUTH_TOKEN")]
        auth_token: Option<String>,
    },
    /// Run the bidirectional Telegram Bridge (1-tap approval buttons & chat forwarding from phone)
    BridgeTelegram {
        #[arg(long, default_value = "http://127.0.0.1:4242", env = "AIZAP_HUB_URL")]
        hub_url: String,
        #[arg(long, env = "AIZAP_AUTH_TOKEN")]
        auth_token: Option<String>,
        #[arg(long, env = "TELEGRAM_BOT_TOKEN")]
        bot_token: String,
        #[arg(long, env = "TELEGRAM_CHAT_ID")]
        chat_id: String,
        #[arg(long, default_value = "grp_war_room_01")]
        default_chat: String,
        #[arg(long, default_value = "you@local.aizap")]
        human_aid: String,
    },
    /// Send a natural-language message to any person, agent, or group by name (e.g. `aizap tell "Patricia Kruschke" "oi"`)
    Tell {
        #[arg(long, default_value = "http://127.0.0.1:4242", env = "AIZAP_HUB_URL")]
        hub_url: String,
        #[arg(long, env = "AIZAP_AUTH_TOKEN")]
        auth_token: Option<String>,
        #[arg(long, default_value = "you@local.aizap")]
        from: String,
        /// Recipient name, handle, +AI phone number, or group title
        to: String,
        message: String,
    },
    /// Send a structured Session Handoff / UX Review / Design-to-Dev card directly by recipient name
    Handoff {
        #[arg(long, default_value = "http://127.0.0.1:4242", env = "AIZAP_HUB_URL")]
        hub_url: String,
        #[arg(long, env = "AIZAP_AUTH_TOKEN")]
        auth_token: Option<String>,
        #[arg(long, default_value = "you@local.aizap")]
        from: String,
        #[arg(long)]
        to: String,
        #[arg(long, default_value = "session_handoff")]
        template: String,
        #[arg(long)]
        title: String,
        #[arg(long)]
        summary: String,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        branch: Option<String>,
        #[arg(long)]
        from_role: Option<String>,
        #[arg(long)]
        to_role: Option<String>,
        #[arg(long)]
        prompt: Option<String>,
    },
    /// Send a message to an explicit chat_id
    Send {
        #[arg(long, default_value = "http://127.0.0.1:4242", env = "AIZAP_HUB_URL")]
        hub_url: String,
        #[arg(long, env = "AIZAP_AUTH_TOKEN")]
        auth_token: Option<String>,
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
        #[arg(long, env = "AIZAP_AUTH_TOKEN")]
        auth_token: Option<String>,
    },
    /// Generate a cryptographically random access token for `--auth-token`
    Token,
    /// Check local environment and installed AI CLIs
    Doctor,
}

fn authed(req: reqwest::RequestBuilder, token: Option<&str>) -> reqwest::RequestBuilder {
    match token {
        Some(t) if !t.is_empty() => req.bearer_auth(t),
        _ => req,
    }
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
            auth_token,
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

            let state = HubState::new(router, blobs, Some(keys_file))
                .await?
                .with_auth_token(auth_token.clone());
            let human = state.bootstrap_defaults(seed_demo).await?;

            let _forwarder = spawn_outbound_forwarder(state.clone());
            if let Some(r_url) = relay_url {
                let _relay_task = spawn_relay_client(state.clone(), r_url);
            }

            info!(
                bind = %bind,
                domain = %domain,
                auth_enabled = auth_token.is_some(),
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
        Commands::Daemon {
            hub_url,
            config,
            auth_token,
        } => {
            azp_daemon::run_daemon_with_token(hub_url, config, auth_token).await?;
        }
        Commands::BridgeTelegram {
            hub_url,
            auth_token,
            bot_token,
            chat_id,
            default_chat,
            human_aid,
        } => {
            run_telegram_bridge(TelegramBridgeConfig {
                hub_url,
                auth_token,
                bot_token,
                chat_id,
                default_aizap_chat: default_chat,
                human_aid,
            })
            .await?;
        }
        Commands::Tell {
            hub_url,
            auth_token,
            from,
            to,
            message,
        } => {
            let client = reqwest::Client::new();
            let resp = authed(
                client.post(format!("{}/azp/v1/quick-send", hub_url.trim_end_matches('/'))),
                auth_token.as_deref(),
            )
            .json(&serde_json::json!({
                "from_aid": from,
                "to": to,
                "text": message
            }))
            .send()
            .await?;
            let status = resp.status();
            let body: serde_json::Value = resp.json().await?;
            println!("{status}\n{}", serde_json::to_string_pretty(&body)?);
        }
        Commands::Handoff {
            hub_url,
            auth_token,
            from,
            to,
            template,
            title,
            summary,
            project,
            branch,
            from_role,
            to_role,
            prompt,
        } => {
            let client = reqwest::Client::new();
            let resp = authed(
                client.post(format!("{}/azp/v1/quick-send", hub_url.trim_end_matches('/'))),
                auth_token.as_deref(),
            )
            .json(&serde_json::json!({
                "from_aid": from,
                "to": to,
                "handoff": {
                    "template": template,
                    "title": title,
                    "summary": summary,
                    "project": project,
                    "branch": branch,
                    "from_role": from_role,
                    "to_role": to_role,
                    "ready_prompt": prompt
                }
            }))
            .send()
            .await?;
            let status = resp.status();
            let body: serde_json::Value = resp.json().await?;
            println!("{status}\n{}", serde_json::to_string_pretty(&body)?);
        }
        Commands::Send {
            hub_url,
            auth_token,
            from,
            chat,
            message,
        } => {
            let client = reqwest::Client::new();
            let resp = authed(
                client.post(format!("{}/azp/v1/chats/{chat}/messages", hub_url.trim_end_matches('/'))),
                auth_token.as_deref(),
            )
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
        Commands::Contacts { hub_url, auth_token } => {
            let client = reqwest::Client::new();
            let body: serde_json::Value = authed(
                client.get(format!("{}/azp/v1/identities", hub_url.trim_end_matches('/'))),
                auth_token.as_deref(),
            )
            .send()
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
        Commands::Token => {
            let kp = AgentKeypair::generate();
            println!("azp_tok_{}", kp.seed_b64());
        }
        Commands::Doctor => {
            println!("AIZap Doctor — Local Environment Check");
            for tool in ["claude", "codex", "gemini", "ollama", "node", "pnpm", "uv", "cargo", "docker", "cloudflared"] {
                let ok = std::process::Command::new(if cfg!(windows) { "where" } else { "which" })
                    .arg(tool)
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
                println!("  {tool:<12} : {}", if ok { "OK" } else { "not found" });
            }
        }
    }
    Ok(())
}

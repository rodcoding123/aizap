#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use azp_core::{AzpRouter, InMemoryEventBus, LocalFsBlobStore, RouterConfig};
use azp_hub::federation::{spawn_outbound_forwarder, spawn_relay_client};
use azp_hub::{build_app, HubState};
use azp_storage_sqlite::SqliteStorage;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::Manager;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

#[tauri::command]
fn get_desktop_status() -> serde_json::Value {
    serde_json::json!({
        "embedded_hub": "http://127.0.0.1:4242",
        "embedded_daemon": true,
        "version": env!("CARGO_PKG_VERSION")
    })
}

fn resolve_data_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("AIZAP_DATA_DIR") {
        return PathBuf::from(custom);
    }
    if let Ok(cwd) = std::env::current_dir() {
        return cwd.join("data");
    }
    PathBuf::from("data")
}

async fn start_embedded_services(data_dir: PathBuf) {
    let bind: SocketAddr = std::env::var("AIZAP_BIND")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| "127.0.0.1:4242".parse().unwrap());
    let domain = std::env::var("AIZAP_DOMAIN").unwrap_or_else(|_| "local.aizap".to_string());
    let relay_url = std::env::var("AIZAP_RELAY_URL").ok();

    if let Err(e) = std::fs::create_dir_all(&data_dir) {
        error!(error = %e, "failed to create desktop data dir");
        return;
    }

    let db_path = data_dir.join("aizap.db");
    let blobs_dir = data_dir.join("blobs");
    let keys_file = data_dir.join("managed_keys.json");

    let storage = match SqliteStorage::open(&db_path) {
        Ok(s) => Arc::new(s),
        Err(e) => {
            error!(error = %e, "failed to open embedded SQLite store");
            return;
        }
    };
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

    let state = match HubState::new(router, blobs, Some(keys_file)).await {
        Ok(s) => s,
        Err(e) => {
            error!(error = %e, "failed to init embedded HubState");
            return;
        }
    };
    if let Err(e) = state.bootstrap_defaults(true).await {
        error!(error = %e, "failed to bootstrap embedded defaults");
        return;
    }

    let _fwd = spawn_outbound_forwarder(state.clone());
    if let Some(r_url) = relay_url {
        let _rel = spawn_relay_client(state.clone(), r_url);
    }

    let app = build_app(state, None);
    let listener = match tokio::net::TcpListener::bind(bind).await {
        Ok(l) => l,
        Err(e) => {
            info!(bind = %bind, error = %e, "port already bound — reusing running AIZap Hub");
            return;
        }
    };

    info!(bind = %bind, domain = %domain, "embedded AIZap Hub listening inside Desktop app");

    // Launch embedded CLI/API auto-responder daemon alongside embedded Hub
    let hub_http = format!("http://{bind}");
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        if let Err(e) = azp_daemon::run_daemon(hub_http, None).await {
            error!(error = %e, "embedded azp-daemon exited");
        }
    });

    if let Err(e) = axum::serve(listener, app).await {
        error!(error = %e, "embedded Hub exited");
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let data_dir = resolve_data_dir();

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![get_desktop_status])
        .setup(move |app| {
            // Spawn embedded Hub + Daemon on Tauri's async runtime
            let dd = data_dir.clone();
            tauri::async_runtime::spawn(async move {
                start_embedded_services(dd).await;
            });

            // Native system tray (Show / Quit)
            let show = MenuItem::with_id(app, "show", "Abrir AIZap", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Sair", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;

            let mut tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("AIZap — Hub + Daemon ativos (127.0.0.1:4242)")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            let _ = tray.build(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running AIZap Desktop application");
}

mod fs_ops;
mod fsm;
mod state;
mod types;
mod watch;
mod ws;

use crate::state::AppState;
use crate::types::WsPayloadEntries;
use crate::ws::ws_handler;
use anyhow::Result;
use axum::Router;
use axum::routing::MethodFilter;
use axum::routing::{get, on};
use axum_server::tls_rustls::RustlsConfig;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::broadcast;
use tower_http::services::{ServeDir, ServeFile};

/// Built SvelteKit SPA (adapter-static output). Serving it here puts the page and
/// the WebSocket on one h2 origin, so the browser upgrades the WS via Extended CONNECT.
const FRONTEND_DIR: &str = "../frontend/build";

/// Default protected/watched directory when `WATCHED_DIR` is unset. Relative to
/// the backend working dir (cwd), so this is `backend/tmp`.
const DEFAULT_WATCHED_DIR: &str = "./tmp";

#[tokio::main]
async fn main() -> Result<()> {
    // Resolve and ensure the watched directory exists.
    let watched_dir =
        std::env::var("WATCHED_DIR").unwrap_or_else(|_| DEFAULT_WATCHED_DIR.to_string());
    let watched_dir = Arc::new(PathBuf::from(watched_dir));
    std::fs::create_dir_all(watched_dir.as_path())?;
    println!("Watching folder: {}", watched_dir.display());

    // Fan-out channel for addressed directory snapshots: the watcher and
    // mutating commands publish one payload per changed directory, every
    // WebSocket connection subscribes.
    let (entries_tx, _) = broadcast::channel::<WsPayloadEntries>(64);

    // Keep the debounced watcher alive for the lifetime of the process (dropping
    // it stops watching).
    let _watcher = watch::start_watcher(watched_dir.clone(), entries_tx.clone())?;

    let state = AppState {
        watched_dir,
        entries_tx,
    };

    let routes = Router::new()
        .route("/hello", get(|| async { "Hello, World!" }))
        // Accept GET (HTTP/1.1 Upgrade) and CONNECT (HTTP/2 Extended CONNECT, RFC 8441).
        .route(
            "/ws",
            on(MethodFilter::GET.or(MethodFilter::CONNECT), ws_handler),
        );

    // Unknown paths fall back to index.html so client-side (SPA) routing works.
    let frontend = ServeDir::new(FRONTEND_DIR)
        .not_found_service(ServeFile::new(format!("{FRONTEND_DIR}/index.html")));

    let app = Router::new()
        .nest("/api", routes)
        .fallback_service(frontend)
        .with_state(state);

    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 3000);
    let config = RustlsConfig::from_pem_file("certs/cert.pem", "certs/key.pem").await?;

    println!("Axum listening on https://{} (TLS + HTTP/2)", addr);

    // Advertise SETTINGS_ENABLE_CONNECT_PROTOCOL (RFC 8441) so HTTP/2 clients can
    // negotiate WebSockets via Extended CONNECT instead of falling back to HTTP/1.1.
    let mut server = axum_server::bind_rustls(addr, config);
    server.http_builder().http2().enable_connect_protocol();
    server.serve(app.into_make_service()).await?;

    Ok(())
}

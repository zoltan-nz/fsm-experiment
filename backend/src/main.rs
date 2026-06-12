mod fsm;
mod state;
mod task;
mod types;
mod ws;

use crate::state::AppState;
use crate::types::TaskState;
use crate::ws::{ws_handler};
use anyhow::Result;
use axum::Router;
use axum::routing::{get, on};
use axum::routing::MethodFilter;
use axum_server::tls_rustls::RustlsConfig;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use tokio::sync::Mutex;
use tower_http::services::{ServeDir, ServeFile};

/// Built SvelteKit SPA (adapter-static output). Serving it here puts the page and
/// the WebSocket on one h2 origin, so the browser upgrades the WS via Extended CONNECT.
const FRONTEND_DIR: &str = "../frontend/build";

#[tokio::main]
async fn main() -> Result<()> {
    let sandbox_root = std::env::temp_dir().join("fsm-sandbox");
    tokio::fs::create_dir_all(&sandbox_root).await?;
    println!("Sandbox root: {}", sandbox_root.display());

    let state = AppState {
        task_state: Arc::new(Mutex::new(TaskState::Pending)),
        sandbox_root: Arc::new(sandbox_root),
    };

    let routes = Router::new()
        .route("/hello", get(|| async { "Hello, World!" }))
        // Accept GET (HTTP/1.1 Upgrade) and CONNECT (HTTP/2 Extended CONNECT, RFC 8441).
        .route("/ws", on(MethodFilter::GET.or(MethodFilter::CONNECT), ws_handler));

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

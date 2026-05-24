use axum::response::IntoResponse;

pub async fn ws_handler() -> impl IntoResponse {
    "WebSocket endpoint"
}

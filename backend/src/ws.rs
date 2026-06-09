use crate::state::AppState;
use crate::types::{WsEnvelope, WsMessage, WsPayloadPing};
use axum::extract::ws::{Message, Utf8Bytes, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use axum::http::Version;
use axum::response::IntoResponse;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use std::io::Bytes;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, mpsc};
use uuid::uuid;

const HEARTBEAT_INTERVAL_SECS: Duration = Duration::from_secs(5);
const CLIENT_TIMEOUT_SECS: Duration = Duration::from_secs(3600);

#[axum::debug_handler]
pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    version: Version,
) -> impl IntoResponse {
    println!("New WS connection, version: {:?}", version);

    ws.on_upgrade(|socket| handle_socket(socket, state))
}

async fn handle_socket(socket: WebSocket, _state: AppState) {
    let (sender, receiver) = socket.split();

    let (tx, rx) = mpsc::channel::<WsEnvelope>(8);

    let last_seen = Arc::new(Mutex::new(Instant::now()));
    let last_seen_for_read = last_seen.clone();
    let last_seen_for_heartbeat = last_seen.clone();
    let tx_for_heartbeat = tx.clone();

    tokio::spawn(read(receiver, last_seen_for_read, tx.clone()));
    tokio::spawn(heartbeat(tx_for_heartbeat, last_seen_for_heartbeat));
    tokio::spawn(write(sender, rx));
}

async fn read(mut receiver: SplitStream<WebSocket>, last_seen: Arc<Mutex<Instant>>, tx: mpsc::Sender<WsEnvelope>) {
    while let Some(result) = receiver.next().await {
        match result {
            Ok(msg) => {
                *last_seen.lock().await = Instant::now();
                match msg {
                    Message::Ping(data) => {
                        println!("Received ping: {:?}", data);
                    }
                    Message::Pong(data) => {
                        println!("Received pong: {:?}", data);
                    }
                    Message::Text(text) => {
                        println!("Received text: {:?}", text);
                        if let Ok(envelope) = serde_json::from_str::<WsEnvelope>(&text) {
                            let _ = tx.send(envelope).await;
                        }
                    }
                    Message::Binary(data) => {
                        println!("Received binary: {:?}", data);
                    }
                    Message::Close(frame) => {
                        println!("Received close: {:?}", frame);
                        break;
                    }
                }
            }
            Err(e) => {
                println!("Error: {}", e);
                break;
            }
        }
    }
}

fn encode_envelope(envelope: WsEnvelope) -> Result<Message, serde_json::Error> {
    let json = serde_json::to_string(&envelope)?;
    Ok(Message::Text(Utf8Bytes::from(json)))
}

async fn write(mut sender: SplitSink<WebSocket, Message>, mut rx: mpsc::Receiver<WsEnvelope>) {
    while let Some(envelope) = rx.recv().await {
        match encode_envelope(envelope) {
            Ok(msg) => {
                if sender.send(msg).await.is_err() {
                    break;
                }
            }
            Err(e) => {
                println!("Error: {}", e);
            }
        }
    }
}

async fn heartbeat(tx: mpsc::Sender<WsEnvelope>, last_seen: Arc<Mutex<Instant>>) {
    let mut interval = tokio::time::interval(HEARTBEAT_INTERVAL_SECS);

    loop {
        interval.tick().await;

        let elapsed = last_seen.lock().await.elapsed();

        if elapsed >= CLIENT_TIMEOUT_SECS {
            println!(
                "Client timed out after {:?} seconds. Closing.",
                elapsed.as_secs()
            );
            break;
        }

        println!(
            "Sending heartbeat ping. Last seen {:?} seconds ago.",
            elapsed.as_secs()
        );

        let payload = serde_json::json!({
            "type": "ping",
            "elapsed": elapsed.as_secs(),
        });

        if tx
            .send(WsEnvelope {
                correlation_id: uuid::Uuid::new_v4().to_string(),
                message: WsMessage::Ping(WsPayloadPing {
                    elapsed: elapsed.as_secs()
                })
            })
            .await
            .is_err()
        {
            println!("Failed to send ping. Client may have disconnected.");
            break;
        }
    }
}

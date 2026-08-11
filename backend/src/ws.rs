use crate::fs_ops::{self, FsError};
use crate::fsm::{TaskEvent, transition};
use crate::state::AppState;
use crate::types::{
    Command, Entry, EntryKind, OperationView, TaskState, WsEnvelope, WsMessage, WsPayloadCommand,
    WsPayloadEntries, WsPayloadLog, WsPayloadPing,
};
use axum::extract::ws::{Message, Utf8Bytes, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use axum::http::Version;
use axum::response::IntoResponse;
use chrono::Utc;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, broadcast, mpsc};
use uuid::Uuid;

const HEARTBEAT_INTERVAL_SECS: Duration = Duration::from_secs(60);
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

async fn handle_socket(socket: WebSocket, state: AppState) {
    let (sender, receiver) = socket.split();
    let (tx, rx) = mpsc::channel::<WsEnvelope>(32);

    // Push an initial folder snapshot so a freshly-connected client renders the
    // current state of the watched directory immediately.
    let snapshot = fs_ops::list_folders(state.watched_dir.as_path());
    let _ = tx.send(folders_envelope(snapshot)).await;

    let last_seen = Arc::new(Mutex::new(Instant::now()));

    tokio::spawn(read(receiver, last_seen.clone(), tx.clone(), state.clone()));
    tokio::spawn(heartbeat(tx.clone(), last_seen.clone()));
    tokio::spawn(forward_folders(state.folders_tx.subscribe(), tx.clone()));
    tokio::spawn(write(sender, rx));
}

async fn read(
    mut receiver: SplitStream<WebSocket>,
    last_seen: Arc<Mutex<Instant>>,
    tx: mpsc::Sender<WsEnvelope>,
    state: AppState,
) {
    while let Some(result) = receiver.next().await {
        match result {
            Ok(msg) => {
                *last_seen.lock().await = Instant::now();
                match msg {
                    Message::Text(text) => {
                        if let Ok(envelope) = serde_json::from_str::<WsEnvelope>(&text) {
                            if let WsMessage::Command(payload) = envelope.message {
                                // Each command runs as its own task so operations
                                // are tracked (and can run) concurrently.
                                tokio::spawn(dispatch_command(
                                    envelope.correlation_id,
                                    payload,
                                    tx.clone(),
                                    state.clone(),
                                ));
                            }
                        }
                    }
                    Message::Close(frame) => {
                        println!("Received close: {:?}", frame);
                        break;
                    }
                    Message::Ping(_) | Message::Pong(_) | Message::Binary(_) => {}
                }
            }
            Err(e) => {
                println!("Error: {}", e);
                break;
            }
        }
    }
}

/// Run one command through the per-operation FSM, emitting an `Operation` message
/// on each transition so the frontend can watch it move
/// Pending -> Running -> Completed | Failed.
async fn dispatch_command(
    op_id: String,
    payload: WsPayloadCommand,
    tx: mpsc::Sender<WsEnvelope>,
    state: AppState,
) {
    let WsPayloadCommand { command, args } = payload;
    let root = state.watched_dir.as_path();

    // Pending
    let mut fsm_state = TaskState::Pending;
    send_operation(&tx, &op_id, &command, &args, &fsm_state).await;

    // Start -> Running
    fsm_state =
        transition(fsm_state, TaskEvent::Start).expect("Pending + Start is a valid transition");
    send_operation(&tx, &op_id, &command, &args, &fsm_state).await;

    // Execute the filesystem operation.
    let name = args.first().cloned().unwrap_or_default();
    let result = match command {
        Command::Mkdir => fs_ops::create_folder(root, &name),
        Command::Rmdir => fs_ops::remove_folder(root, &name),
        Command::List => Ok(()),
        Command::Touch | Command::Rm => Err(FsError::Io("not implemented yet".into())),
    };

    match result {
        Ok(()) => {
            fsm_state = transition(fsm_state, TaskEvent::Success)
                .expect("Running + Success is a valid transition");
            send_log(&tx, &describe_success(&command, &name)).await;

            match command {
                // List doesn't mutate the FS, so reply directly to the requester.
                Command::List => {
                    send_folders(&tx, fs_ops::list_folders(root)).await;
                }
                // mkdir/rmdir changed the FS: broadcast a fresh snapshot to every
                // client immediately (the watcher is the safety net for changes
                // made outside the app).
                Command::Mkdir | Command::Rmdir => {
                    let _ = state.folders_tx.send(fs_ops::list_folders(root));
                }
                Command::Touch | Command::Rm => { /* not implemented yet */ }
            }
        }
        Err(err) => {
            let reason = err.to_string();
            fsm_state = transition(
                fsm_state,
                TaskEvent::Error {
                    reason: reason.clone(),
                },
            )
            .expect("Running + Error is a valid transition");
            send_log(&tx, &format!("error: {reason}")).await;
        }
    }

    send_operation(&tx, &op_id, &command, &args, &fsm_state).await;
}

fn describe_success(command: &Command, name: &str) -> String {
    match command {
        Command::Mkdir => format!("created folder \"{name}\""),
        Command::Rmdir => format!("removed folder \"{name}\""),
        Command::List => format!("listed contents of \"{name}\""),
        Command::Touch => format!("created file \"{name}\""),
        Command::Rm => format!("removed file \"{name}\""),
    }
}

/// Drain the shared folder broadcast into this connection's outbound channel, so
/// watcher events and other clients' changes reach this client in real time.
async fn forward_folders(mut rx: broadcast::Receiver<Vec<String>>, tx: mpsc::Sender<WsEnvelope>) {
    loop {
        match rx.recv().await {
            Ok(folders) => {
                if tx.send(folders_envelope(folders)).await.is_err() {
                    break; // client gone
                }
            }
            // We only care about the latest snapshot, so a lag just means skip ahead.
            Err(broadcast::error::RecvError::Lagged(_)) => continue,
            Err(broadcast::error::RecvError::Closed) => break,
        }
    }
}

// --- outbound message helpers ---

fn envelope(correlation_id: String, message: WsMessage) -> WsEnvelope {
    WsEnvelope {
        unix_timestamp_us: Utc::now().timestamp_micros(),
        correlation_id,
        message,
    }
}

fn folders_envelope(folders: Vec<String>) -> WsEnvelope {
    let entries = folders
        .into_iter()
        .map(|name| Entry {
            name,
            kind: EntryKind::Dir,
        })
        .collect::<Vec<Entry>>();

    envelope(
        Uuid::new_v4().to_string(),
        WsMessage::Entries(WsPayloadEntries {
            path: String::new(),
            entries,
        }),
    )
}

async fn send_operation(
    tx: &mpsc::Sender<WsEnvelope>,
    id: &str,
    command: &Command,
    args: &[String],
    state: &TaskState,
) {
    let view = OperationView {
        id: id.to_string(),
        command: command.clone(),
        args: args.to_vec(),
        state: state.clone(),
    };
    let _ = tx
        .send(envelope(id.to_string(), WsMessage::Operation(view)))
        .await;
}

async fn send_folders(tx: &mpsc::Sender<WsEnvelope>, folders: Vec<String>) {
    let _ = tx.send(folders_envelope(folders)).await;
}

async fn send_log(tx: &mpsc::Sender<WsEnvelope>, message: &str) {
    let _ = tx
        .send(envelope(
            Uuid::new_v4().to_string(),
            WsMessage::Log(WsPayloadLog {
                message: message.to_string(),
            }),
        ))
        .await;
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

        if tx
            .send(envelope(
                Uuid::new_v4().to_string(),
                WsMessage::Ping(WsPayloadPing {
                    elapsed: elapsed.as_secs(),
                }),
            ))
            .await
            .is_err()
        {
            println!("Failed to send ping. Client may have disconnected.");
            break;
        }
    }
}

use crate::fs_ops::{self, FsError, RelPath};
use crate::fsm::{TaskEvent, transition};
use crate::state::AppState;
use crate::types::{
    Command, Entry, OperationView, TaskState, WsEnvelope, WsMessage, WsPayloadCommand,
    WsPayloadEntries, WsPayloadLog, WsPayloadPing,
};
use axum::extract::ws::{Message, Utf8Bytes, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use axum::http::Version;
use axum::response::IntoResponse;
use chrono::Utc;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use std::path::Path;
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

    // Push the root listing so a freshly-connected client renders the current
    // state of the watched directory immediately.
    let snapshot = fs_ops::list_entries(state.watched_dir.as_path(), &RelPath::root())
        .unwrap_or_default();
    let _ = tx
        .send(entries_envelope(WsPayloadEntries {
            path: String::new(),
            entries: snapshot,
        }))
        .await;

    let last_seen = Arc::new(Mutex::new(Instant::now()));

    tokio::spawn(read(receiver, last_seen.clone(), tx.clone(), state.clone()));
    tokio::spawn(heartbeat(tx.clone(), last_seen.clone()));
    tokio::spawn(forward_entries(state.entries_tx.subscribe(), tx.clone()));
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
                        if let Ok(envelope) = serde_json::from_str::<WsEnvelope>(&text)
                            && let WsMessage::Command(payload) = envelope.message
                        {
                            // Each command runs as its own task so operations are
                            // tracked (and can run) concurrently.
                            tokio::spawn(dispatch_command(
                                envelope.correlation_id,
                                payload,
                                tx.clone(),
                                state.clone(),
                            ));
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

/// What a successful command asks the dispatcher to do next. Reads reply only to
/// the requester; mutations refresh the *parent* directory for every client.
enum Effect {
    Reply { path: String, entries: Vec<Entry> },
    BroadcastDir { parent: RelPath },
}

struct CommandSuccess {
    log_message: String,
    effect: Effect,
}

/// All per-command knowledge lives here: which `fs_ops` call runs and which
/// effect a generic FSM pump then interprets. `args[0]` is a root-relative path
/// for every command, validated once by the caller before this runs.
fn execute_command(
    root: &Path,
    command: &Command,
    relative: &RelPath,
) -> Result<CommandSuccess, FsError> {
    match command {
        Command::List => {
            let entries = fs_ops::list_entries(root, relative)?;
            Ok(CommandSuccess {
                log_message: describe_success(command, relative.as_str()),
                effect: Effect::Reply {
                    path: relative.as_str().to_string(),
                    entries,
                },
            })
        }
        Command::Mkdir => {
            fs_ops::create_folder(root, relative)?;
            Ok(mutation_success(command, relative))
        }
        Command::Rmdir => {
            fs_ops::remove_folder(root, relative)?;
            Ok(mutation_success(command, relative))
        }
        Command::Touch => {
            fs_ops::create_file(root, relative)?;
            Ok(mutation_success(command, relative))
        }
        Command::Rm => {
            fs_ops::remove_file(root, relative)?;
            Ok(mutation_success(command, relative))
        }
    }
}

/// A mutation changed `relative`; its parent directory's listing is now stale.
fn mutation_success(command: &Command, relative: &RelPath) -> CommandSuccess {
    CommandSuccess {
        log_message: describe_success(command, relative.as_str()),
        effect: Effect::BroadcastDir {
            parent: relative.parent(),
        },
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

    // Validate the path once (args[0] is a root-relative path for every command),
    // then execute.
    let outcome = match RelPath::parse(args.first().map(String::as_str).unwrap_or("")) {
        Ok(relative) => execute_command(root, &command, &relative),
        Err(err) => Err(err),
    };

    match outcome {
        Ok(success) => {
            fsm_state = transition(fsm_state, TaskEvent::Success)
                .expect("Running + Success is a valid transition");
            send_log(&tx, &success.log_message).await;
            apply_effect(&tx, &state, success.effect).await;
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

/// Interpret a successful command's effect: reply to the requester (reads) or
/// broadcast the refreshed parent directory to every client (mutations).
async fn apply_effect(tx: &mpsc::Sender<WsEnvelope>, state: &AppState, effect: Effect) {
    match effect {
        Effect::Reply { path, entries } => {
            send_entries(tx, &path, entries).await;
        }
        Effect::BroadcastDir { parent } => {
            // Broadcast immediately; the watcher is the safety net for changes
            // made outside the app.
            if let Ok(entries) = fs_ops::list_entries(state.watched_dir.as_path(), &parent) {
                let _ = state.entries_tx.send(WsPayloadEntries {
                    path: parent.as_str().to_string(),
                    entries,
                });
            }
        }
    }
}

fn describe_success(command: &Command, name: &str) -> String {
    let target = if name.is_empty() { "root" } else { name };
    match command {
        Command::Mkdir => format!("created folder \"{target}\""),
        Command::Rmdir => format!("removed folder \"{target}\""),
        Command::List => format!("listed \"{target}\""),
        Command::Touch => format!("created file \"{target}\""),
        Command::Rm => format!("removed \"{target}\""),
    }
}

/// Drain the shared addressed-entries broadcast into this connection's outbound
/// channel, so watcher events and other clients' changes reach this client.
async fn forward_entries(
    mut rx: broadcast::Receiver<WsPayloadEntries>,
    tx: mpsc::Sender<WsEnvelope>,
) {
    loop {
        match rx.recv().await {
            Ok(payload) => {
                if tx.send(entries_envelope(payload)).await.is_err() {
                    break; // client gone
                }
            }
            // A lagging slow consumer just skips ahead to the latest snapshots.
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

fn entries_envelope(payload: WsPayloadEntries) -> WsEnvelope {
    envelope(Uuid::new_v4().to_string(), WsMessage::Entries(payload))
}

async fn send_entries(tx: &mpsc::Sender<WsEnvelope>, path: &str, entries: Vec<Entry>) {
    let message = WsMessage::Entries(WsPayloadEntries {
        path: path.to_string(),
        entries,
    });
    let _ = tx.send(envelope(Uuid::new_v4().to_string(), message)).await;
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

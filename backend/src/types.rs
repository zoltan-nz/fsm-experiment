use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq)]
#[ts(export, export_to = "task-state.ts")]
pub enum TaskState {
    Pending,
    Running,
    Completed,
    Failed { reason: String },
    Cancelled,
    Reset,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "ws-payload-log.ts")]
pub struct WsPayloadLog {
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "command.ts")]
pub enum Command {
    Mkdir,
    Rmdir,
    List,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "ws-payload-command.ts")]
pub struct WsPayloadCommand {
    pub command: Command,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "ws-payload-ping.ts")]
pub struct WsPayloadPing {
    pub elapsed: u64,
}

/// A single tracked operation and its current FSM state. `id` mirrors the
/// originating command's `correlation_id`, so the frontend can update the same
/// row as the machine moves Pending -> Running -> Completed | Failed.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "operation-view.ts")]
pub struct OperationView {
    pub id: String,
    pub command: Command,
    pub args: Vec<String>,
    pub state: TaskState,
}

/// Snapshot of the subdirectories in the watched folder. Broadcast to every
/// client on connect and on each filesystem watch event.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "ws-payload-folders.ts")]
pub struct WsPayloadFolders {
    pub folders: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[serde(tag = "type", content = "payload")]
#[ts(export, export_to = "ws-message.ts")]
pub enum WsMessage {
    Operation(OperationView),
    Folders(WsPayloadFolders),
    Log(WsPayloadLog),
    Command(WsPayloadCommand),
    Ping(WsPayloadPing),
}

#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[ts(export, export_to = "ws-envelope.ts")]
pub struct WsEnvelope {
    pub unix_timestamp_us: i64,
    pub correlation_id: String,

    #[serde(flatten)]
    pub message: WsMessage,
}

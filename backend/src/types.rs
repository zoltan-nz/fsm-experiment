use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq)]
pub enum TaskState {
    Pending,
    Running,
    Completed,
    Failed { reason: String },
    Cancelled,
    Reset,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct WsPayloadLog {
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    Mkdir,
    Rmdir,
    List,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct WsPayloadCommand {
    pub command: Command,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct WsPayloadPing {
    pub elapsed: u64,
}

/// A single tracked operation and its current FSM state. `id` mirrors the
/// originating command's `correlation_id`, so the frontend can update the same
/// row as the machine moves Pending -> Running -> Completed | Failed.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct OperationView {
    pub id: String,
    pub command: Command,
    pub args: Vec<String>,
    pub state: TaskState,
}

/// Snapshot of the subdirectories in the watched folder. Broadcast to every
/// client on connect and on each filesystem watch event.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct WsPayloadFolders {
    pub folders: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Type)]
#[serde(tag = "type", content = "payload")]
pub enum WsMessage {
    Operation(OperationView),
    Folders(WsPayloadFolders),
    Log(WsPayloadLog),
    Command(WsPayloadCommand),
    Ping(WsPayloadPing),
}

#[derive(Debug, Clone, Deserialize, Serialize, Type)]
pub struct WsEnvelope {
    pub unix_timestamp_us: i64,
    pub correlation_id: String,

    #[serde(flatten)]
    pub message: WsMessage,
}

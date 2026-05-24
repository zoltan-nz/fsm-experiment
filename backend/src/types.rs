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
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "ws-payload-log.ts")]
pub struct WsPayloadLog {
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "ws-payload-run.ts")]
pub struct WsPayloadRun {
    pub command: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[serde(tag = "type", content = "payload")]
#[ts(export, export_to = "ws-message.ts")]
pub enum WsMessage {
    State(TaskState),
    Log(WsPayloadLog),
    Run(WsPayloadRun),
}

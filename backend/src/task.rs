use crate::fsm::{InvalidTransition, TaskEvent, transition};
use crate::state::AppState;
use crate::types::{TaskState, WsEnvelope, WsMessage, WsPayloadLog, WsPayloadRun};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

const TASK_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_FOLDER_NAME_LEN: usize = 64;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum RunRequestError {
    #[error("command not allowed: {0}")]
    CommandNotAllowed(String),
    #[error("mkdir expects exactly one folder name argument")]
    WrongArgCount,
    #[error("invalid folder name: {0}")]
    InvalidFolderName(String),
    #[error("a task is already running")]
    TaskAlreadyRunning,
}

/// Entry point for a client `Run` request: validate, claim the task slot,
/// then drive the subprocess through the FSM lifecycle.
pub async fn handle_run(
    state: AppState,
    tx: mpsc::Sender<WsEnvelope>,
    correlation_id: String,
    run: WsPayloadRun,
) {
    let folder = match validate_run(&run) {
        Ok(folder) => folder,
        Err(err) => {
            send_log(&tx, &correlation_id, format!("rejected: {err}")).await;
            return;
        }
    };

    if let Err(err) = claim_task_slot(&state).await {
        send_log(&tx, &correlation_id, format!("rejected: {err}")).await;
        return;
    }
    send_state(&tx, &correlation_id, TaskState::Pending).await;

    if apply_event(&state, &tx, &correlation_id, TaskEvent::Start)
        .await
        .is_err()
    {
        // Another connection won the Start race; the FSM rejected ours.
        send_log(
            &tx,
            &correlation_id,
            format!("rejected: {}", RunRequestError::TaskAlreadyRunning),
        )
        .await;
        return;
    }

    run_mkdir(&state, &tx, &correlation_id, &folder).await;
}

/// Only `mkdir` with one safe folder name is allowed. The name is a single path
/// component, so the command can never touch anything outside the sandbox.
fn validate_run(run: &WsPayloadRun) -> Result<String, RunRequestError> {
    if run.command != "mkdir" {
        return Err(RunRequestError::CommandNotAllowed(run.command.clone()));
    }
    let [folder] = run.args.as_slice() else {
        return Err(RunRequestError::WrongArgCount);
    };
    if !is_safe_folder_name(folder) {
        return Err(RunRequestError::InvalidFolderName(folder.clone()));
    }
    Ok(folder.clone())
}

fn is_safe_folder_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_FOLDER_NAME_LEN
        && name != "."
        && name != ".."
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Begin a fresh lifecycle in the single task slot. Rejected while a task is
/// running; terminal states (Completed / Failed / Cancelled) are replaced.
async fn claim_task_slot(state: &AppState) -> Result<(), RunRequestError> {
    let mut task_state = state.task_state.lock().await;
    if *task_state == TaskState::Running {
        return Err(RunRequestError::TaskAlreadyRunning);
    }
    *task_state = TaskState::Pending;
    Ok(())
}

/// The single mutation path for the shared FSM: lock narrowly, transition,
/// store, release — then push the new state to the client.
async fn apply_event(
    state: &AppState,
    tx: &mpsc::Sender<WsEnvelope>,
    correlation_id: &str,
    event: TaskEvent,
) -> Result<TaskState, InvalidTransition> {
    let next = {
        let mut task_state = state.task_state.lock().await;
        let next = transition(task_state.clone(), event)?;
        *task_state = next.clone();
        next
    }; // guard dropped before any await
    send_state(tx, correlation_id, next.clone()).await;
    Ok(next)
}

async fn run_mkdir(
    state: &AppState,
    tx: &mpsc::Sender<WsEnvelope>,
    correlation_id: &str,
    folder: &str,
) {
    let sandbox = state.sandbox_root.as_ref();

    let mut child = match spawn_mkdir(sandbox, folder) {
        Ok(child) => child,
        Err(err) => {
            finish(
                state,
                tx,
                correlation_id,
                TaskEvent::Error {
                    reason: format!("spawn failed: {err}"),
                },
            )
            .await;
            return;
        }
    };

    let stdout_reader =
        spawn_line_reader(child.stdout.take(), "stdout", tx.clone(), correlation_id.to_string());
    let stderr_reader =
        spawn_line_reader(child.stderr.take(), "stderr", tx.clone(), correlation_id.to_string());

    let event = wait_for_exit(&mut child).await;

    // Pipes are closed by now (exit or kill) → readers hit EOF. Draining them
    // guarantees every log line is enqueued before the final State message.
    drain_reader(stdout_reader).await;
    drain_reader(stderr_reader).await;

    if matches!(event, TaskEvent::Success) {
        send_log(
            tx,
            correlation_id,
            format!("created: {}", sandbox.join(folder).display()),
        )
        .await;
    }
    finish(state, tx, correlation_id, event).await;
}

fn spawn_mkdir(sandbox: &Path, folder: &str) -> std::io::Result<Child> {
    Command::new("mkdir")
        .arg("--") // end of options: a folder name can never be parsed as a flag
        .arg(folder)
        .current_dir(sandbox)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
}

async fn wait_for_exit(child: &mut Child) -> TaskEvent {
    match tokio::time::timeout(TASK_TIMEOUT, child.wait()).await {
        Ok(Ok(status)) if status.success() => TaskEvent::Success,
        Ok(Ok(status)) => TaskEvent::Error {
            reason: format!("mkdir exited with {status}"),
        },
        Ok(Err(err)) => TaskEvent::Error {
            reason: format!("failed to wait for mkdir: {err}"),
        },
        Err(_) => {
            if let Err(err) = child.kill().await {
                println!("Failed to kill timed-out child: {err}");
            }
            TaskEvent::Timeout {
                reason: format!("timed out after {}s", TASK_TIMEOUT.as_secs()),
            }
        }
    }
}

async fn finish(
    state: &AppState,
    tx: &mpsc::Sender<WsEnvelope>,
    correlation_id: &str,
    event: TaskEvent,
) {
    if let Err(err) = apply_event(state, tx, correlation_id, event).await {
        println!("FSM rejected final event: {err}");
    }
}

/// Decoupled stream reader: its own task, line-buffered, forwards each line as
/// a Log message. EOF ends the loop — no select! coupling, no busy spin.
fn spawn_line_reader<R>(
    stream: Option<R>,
    label: &'static str,
    tx: mpsc::Sender<WsEnvelope>,
    correlation_id: String,
) -> Option<JoinHandle<()>>
where
    R: AsyncRead + Unpin + Send + 'static,
{
    let stream = stream?;
    Some(tokio::spawn(async move {
        let mut lines = BufReader::new(stream).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            send_log(&tx, &correlation_id, format!("[{label}] {line}")).await;
        }
    }))
}

async fn drain_reader(handle: Option<JoinHandle<()>>) {
    if let Some(handle) = handle {
        let _ = handle.await;
    }
}

async fn send_state(tx: &mpsc::Sender<WsEnvelope>, correlation_id: &str, task_state: TaskState) {
    send(tx, correlation_id, WsMessage::State(task_state)).await;
}

async fn send_log(tx: &mpsc::Sender<WsEnvelope>, correlation_id: &str, message: String) {
    send(tx, correlation_id, WsMessage::Log(WsPayloadLog { message })).await;
}

async fn send(tx: &mpsc::Sender<WsEnvelope>, correlation_id: &str, message: WsMessage) {
    let envelope = WsEnvelope {
        correlation_id: correlation_id.to_string(),
        message,
    };
    if tx.send(envelope).await.is_err() {
        println!("Client disconnected; dropping outbound message.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(command: &str, args: &[&str]) -> WsPayloadRun {
        WsPayloadRun {
            command: command.into(),
            args: args.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn accepts_simple_folder_name() {
        assert_eq!(
            validate_run(&run("mkdir", &["my_folder"])),
            Ok("my_folder".into())
        );
    }

    #[test]
    fn accepts_dots_dashes_underscores() {
        assert_eq!(
            validate_run(&run("mkdir", &["a.b-c_d1"])),
            Ok("a.b-c_d1".into())
        );
    }

    #[test]
    fn rejects_other_commands() {
        assert_eq!(
            validate_run(&run("rm", &["-rf"])),
            Err(RunRequestError::CommandNotAllowed("rm".into()))
        );
    }

    #[test]
    fn rejects_wrong_arg_count() {
        assert_eq!(
            validate_run(&run("mkdir", &[])),
            Err(RunRequestError::WrongArgCount)
        );
        assert_eq!(
            validate_run(&run("mkdir", &["a", "b"])),
            Err(RunRequestError::WrongArgCount)
        );
    }

    #[test]
    fn rejects_path_traversal() {
        for bad in ["..", ".", "../evil", "a/b", "/abs", "a\\b"] {
            assert_eq!(
                validate_run(&run("mkdir", &[bad])),
                Err(RunRequestError::InvalidFolderName(bad.into())),
                "expected rejection for {bad:?}"
            );
        }
    }

    #[test]
    fn rejects_flag_like_names() {
        assert_eq!(
            validate_run(&run("mkdir", &["-p"])),
            Err(RunRequestError::InvalidFolderName("-p".into()))
        );
    }

    #[test]
    fn rejects_overlong_names() {
        let long = "a".repeat(MAX_FOLDER_NAME_LEN + 1);
        assert_eq!(
            validate_run(&run("mkdir", &[long.as_str()])),
            Err(RunRequestError::InvalidFolderName(long.clone()))
        );
    }
}

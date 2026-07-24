use crate::{InspectResultBatchEvent, TaskProgressEvent};
use chrono::Utc;
use tauri::{AppHandle, Emitter};

const DEFAULT_AUTH_REGISTRY_BATCH_SIZE: usize = 50;
const MAX_AUTH_REGISTRY_BATCH_SIZE: usize = 500;
const DEFAULT_INSPECT_RESULT_BATCH_SIZE: usize = 1;
const MAX_INSPECT_RESULT_BATCH_SIZE: usize = 100;
pub(crate) const AUTH_REGISTRY_PROGRESS_EVENT: &str = "auth-registry-progress";
pub(crate) const INSPECT_PROGRESS_EVENT: &str = "inspect-progress";
pub(crate) const INSPECT_RESULT_BATCH_EVENT: &str = "inspect-result-batch";
pub(crate) const REVERSE_PROGRESS_EVENT: &str = "reverse-progress";

pub(crate) fn task_id_or_default(task_id: &Option<String>, fallback: &str) -> String {
    task_id
        .as_ref()
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("{fallback}-{}", Utc::now().timestamp_millis()))
}

pub(crate) fn auth_registry_batch_size(batch_size: Option<usize>) -> usize {
    batch_size
        .unwrap_or(DEFAULT_AUTH_REGISTRY_BATCH_SIZE)
        .clamp(1, MAX_AUTH_REGISTRY_BATCH_SIZE)
}

pub(crate) fn inspect_result_batch_size(batch_size: Option<usize>) -> usize {
    batch_size
        .unwrap_or(DEFAULT_INSPECT_RESULT_BATCH_SIZE)
        .clamp(1, MAX_INSPECT_RESULT_BATCH_SIZE)
}

pub(crate) fn emit_task_progress(
    app: Option<&AppHandle>,
    event_name: &str,
    payload: TaskProgressEvent,
) {
    if let Some(app) = app {
        let _ = app.emit(event_name, payload);
    }
}

pub(crate) fn emit_inspect_result_batch(app: Option<&AppHandle>, payload: InspectResultBatchEvent) {
    if let Some(app) = app {
        let _ = app.emit(INSPECT_RESULT_BATCH_EVENT, payload);
    }
}

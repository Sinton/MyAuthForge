use crate::tasks::TASK_UPDATED_EVENT;
use crate::{InspectResultBatchEvent, TaskManager, TaskProgressEvent};
use chrono::Utc;
use tauri::{AppHandle, Emitter, Manager};

const DEFAULT_AUTH_REGISTRY_BATCH_SIZE: usize = 50;
const MAX_AUTH_REGISTRY_BATCH_SIZE: usize = 500;
const DEFAULT_INSPECT_RESULT_BATCH_SIZE: usize = 1;
const MAX_INSPECT_RESULT_BATCH_SIZE: usize = 100;
pub(crate) const AUTH_REGISTRY_PROGRESS_EVENT: &str = "auth-registry-progress";
pub(crate) const INSPECT_PROGRESS_EVENT: &str = "inspect-progress";
pub(crate) const INSPECT_RESULT_BATCH_EVENT: &str = "inspect-result-batch";
pub(crate) const REVERSE_PROGRESS_EVENT: &str = "reverse-progress";
pub(crate) const CONVERT_PROGRESS_EVENT: &str = "convert-progress";
pub(crate) const SPLIT_PROGRESS_EVENT: &str = "split-progress";
pub(crate) const PREFLIGHT_PROGRESS_EVENT: &str = "preflight-progress";
pub(crate) const PREVIEW_PROGRESS_EVENT: &str = "preview-progress";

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
    mut payload: TaskProgressEvent,
) {
    if let Some(app) = app {
        if let Some(tasks) = app.try_state::<TaskManager>() {
            if let Some(snapshot) = tasks.update_progress(&payload) {
                payload.performance = Some(snapshot.performance.clone());
                let _ = app.emit(TASK_UPDATED_EVENT, snapshot);
            }
        }
        let _ = app.emit(event_name, payload);
    }
}

pub(crate) fn emit_inspect_result_batch(app: Option<&AppHandle>, payload: InspectResultBatchEvent) {
    if let Some(app) = app {
        if let Some(tasks) = app.try_state::<TaskManager>() {
            let _ = tasks.record_result_batch(&payload.task_id);
        }
        let _ = app.emit(INSPECT_RESULT_BATCH_EVENT, payload);
    }
}

pub(crate) fn observe_task_workload(
    app: Option<&AppHandle>,
    task_id: &str,
    active: usize,
    queued: usize,
) {
    if let Some(tasks) = app.and_then(|app| app.try_state::<TaskManager>()) {
        let _ = tasks.observe_workload(task_id, active, queued);
    }
}

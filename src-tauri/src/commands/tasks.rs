use crate::tasks::TASK_UPDATED_EVENT;
use crate::{CommandResult, ProtocolManifest, TaskManager, TaskSnapshot};
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub(crate) fn cancel_task(
    app: AppHandle,
    tasks: State<'_, TaskManager>,
    task_id: String,
) -> CommandResult<TaskSnapshot> {
    let snapshot = tasks.cancel(&task_id)?;
    let _ = app.emit(TASK_UPDATED_EVENT, snapshot.clone());
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn get_task_status(
    tasks: State<'_, TaskManager>,
    task_id: String,
) -> CommandResult<TaskSnapshot> {
    tasks.get(&task_id)
}

#[tauri::command]
pub(crate) fn list_tasks(tasks: State<'_, TaskManager>) -> Vec<TaskSnapshot> {
    tasks.list()
}

#[tauri::command]
pub(crate) fn get_protocol_manifest() -> ProtocolManifest {
    ProtocolManifest::current()
}

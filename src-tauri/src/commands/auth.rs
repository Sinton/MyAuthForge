use super::outcomes::inspect_outcome;
use crate::auth_registry::{
    inner_load_auth_directory_with_cancellation, inner_move_auth_files_to_trash,
};
use crate::command_runner::{run_blocking_command, run_managed_async};
use crate::events::task_id_or_default;
use crate::{
    AuthRegistryRequest, CommandResult, InspectSummary, TaskKind, TaskManager, TrashMoveRequest,
    TrashMoveSummary,
};
use tauri::{AppHandle, State};

#[tauri::command]
pub(crate) async fn load_auth_directory(
    app: AppHandle,
    tasks: State<'_, TaskManager>,
    mut request: AuthRegistryRequest,
) -> CommandResult<InspectSummary> {
    let task_id = task_id_or_default(&request.task_id, "auth-registry");
    request.task_id = Some(task_id.clone());
    let task_app = app.clone();
    run_managed_async(
        &app,
        tasks.inner(),
        task_id,
        TaskKind::AuthRegistry,
        move |cancellation| async move {
            inner_load_auth_directory_with_cancellation(
                request,
                Some(&task_app),
                Some(&cancellation),
            )
            .await
        },
        inspect_outcome,
    )
    .await
}

#[tauri::command]
pub(crate) async fn move_auth_files_to_trash(
    request: TrashMoveRequest,
) -> CommandResult<TrashMoveSummary> {
    run_blocking_command("移动认证文件", move || {
        inner_move_auth_files_to_trash(request)
    })
    .await
}

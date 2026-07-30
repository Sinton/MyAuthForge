use super::outcomes::inspect_outcome;
use crate::auth_registry::inner_move_auth_files_to_trash;
use crate::codex::inner_inspect_codex_accounts_with_cancellation;
use crate::command_runner::{run_blocking_command, run_managed_async};
use crate::events::task_id_or_default;
use crate::{
    CommandResult, InspectBulkMoveRequest, InspectBulkPreview, InspectBulkPreviewRequest,
    InspectRequest, InspectResultCache, InspectResultPage, InspectResultPageRequest,
    InspectSummary, TaskKind, TaskManager, TrashMoveRequest, TrashMoveSummary,
};
use tauri::{AppHandle, State};

#[tauri::command]
pub(crate) async fn inspect_codex_accounts(
    app: AppHandle,
    tasks: State<'_, TaskManager>,
    result_cache: State<'_, InspectResultCache>,
    mut request: InspectRequest,
) -> CommandResult<InspectSummary> {
    let task_id = task_id_or_default(&request.task_id, "inspect");
    request.task_id = Some(task_id.clone());
    let task_app = app.clone();
    let cache = result_cache.inner().clone();
    let cache_task_id = task_id.clone();
    run_managed_async(
        &app,
        tasks.inner(),
        task_id,
        TaskKind::Inspect,
        move |cancellation| async move {
            cache.begin(&cache_task_id)?;
            let result = inner_inspect_codex_accounts_with_cancellation(
                request,
                Some(&task_app),
                Some(&cancellation),
                Some(&cache),
            )
            .await;
            match result {
                Ok(summary) => match cache.complete(&cache_task_id, summary.counts.clone()) {
                    Ok(()) => Ok(summary),
                    Err(error) => {
                        cache.abort(&cache_task_id);
                        Err(error)
                    }
                },
                Err(error) => {
                    cache.abort(&cache_task_id);
                    Err(error)
                }
            }
        },
        inspect_outcome,
    )
    .await
}

#[tauri::command]
pub(crate) async fn get_inspect_result_page(
    result_cache: State<'_, InspectResultCache>,
    request: InspectResultPageRequest,
) -> CommandResult<InspectResultPage> {
    let cache = result_cache.inner().clone();
    run_blocking_command("读取巡检结果", move || cache.page(request)).await
}

#[tauri::command]
pub(crate) async fn preview_inspect_bulk_move(
    result_cache: State<'_, InspectResultCache>,
    request: InspectBulkPreviewRequest,
) -> CommandResult<InspectBulkPreview> {
    let cache = result_cache.inner().clone();
    run_blocking_command("预览巡检批量操作", move || {
        cache.preview_bulk_move(request)
    })
    .await
}

#[tauri::command]
pub(crate) async fn move_inspect_results_to_trash(
    result_cache: State<'_, InspectResultCache>,
    request: InspectBulkMoveRequest,
) -> CommandResult<TrashMoveSummary> {
    let cache = result_cache.inner().clone();
    run_blocking_command("批量移动巡检结果", move || {
        let paths = cache.bulk_move_paths(&request)?;
        inner_move_auth_files_to_trash(TrashMoveRequest {
            paths,
            trash_dir: request.trash_dir,
        })
    })
    .await
}

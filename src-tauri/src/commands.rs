use crate::auth_registry::{
    inner_load_auth_directory_with_cancellation, inner_move_auth_files_to_trash,
};
use crate::codex::inner_inspect_codex_accounts_with_cancellation;
use crate::command_runner::{run_blocking_command, run_managed_async, run_managed_blocking};
use crate::conversion::{
    inner_convert_to_sub2api_with_cancellation, inner_preview_sub2api_with_cancellation,
    inner_split_sub2api_with_cancellation, inner_sub2api_to_cpa_with_cancellation,
};
use crate::conversion_plan::inner_check_output_conflicts_with_cancellation;
use crate::events::task_id_or_default;
use crate::tasks::TASK_UPDATED_EVENT;
use crate::{
    AuthRegistryRequest, CommandResult, ConvertRequest, ConvertSummary, InspectRequest,
    InspectResultCache, InspectResultPage, InspectResultPageRequest, InspectSummary,
    OutputConflictRequest, OutputConflictSummary, PreparedTaskManager, PreviewSub2apiRequest,
    ReverseRequest, ReverseSummary, SplitRequest, SplitSummary, Sub2apiPreviewSummary, TaskKind,
    TaskManager, TaskOutcome, TaskSnapshot, TrashMoveRequest, TrashMoveSummary,
};
use serde_json::json;
use tauri::{AppHandle, Emitter, State};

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

#[tauri::command]
pub(crate) async fn convert_to_sub2api(
    app: AppHandle,
    tasks: State<'_, TaskManager>,
    prepared_tasks: State<'_, PreparedTaskManager>,
    mut request: ConvertRequest,
) -> CommandResult<ConvertSummary> {
    request = request.normalized();
    let task_id = task_id_or_default(&request.task_id, "convert");
    request.task_id = Some(task_id.clone());
    let prepared_tasks = prepared_tasks.inner().clone();
    run_managed_blocking(
        &app,
        tasks.inner(),
        task_id,
        TaskKind::Convert,
        "账号合并",
        move |task_app, cancellation| {
            inner_convert_to_sub2api_with_cancellation(
                request,
                Some(&task_app),
                Some(&cancellation),
                Some(&prepared_tasks),
            )
        },
        convert_outcome,
    )
    .await
}

#[tauri::command]
pub(crate) async fn check_output_conflicts(
    app: AppHandle,
    tasks: State<'_, TaskManager>,
    prepared_tasks: State<'_, PreparedTaskManager>,
    mut request: OutputConflictRequest,
) -> CommandResult<OutputConflictSummary> {
    let task_id = task_id_or_default(&request.task_id, "preflight");
    request.task_id = Some(task_id.clone());
    let prepared_tasks = prepared_tasks.inner().clone();
    run_managed_blocking(
        &app,
        tasks.inner(),
        task_id,
        TaskKind::Preflight,
        "输出路径检查",
        move |task_app, cancellation| {
            inner_check_output_conflicts_with_cancellation(
                &request,
                Some(&task_app),
                Some(&cancellation),
                Some(&prepared_tasks),
            )
        },
        preflight_outcome,
    )
    .await
}

#[tauri::command]
pub(crate) async fn sub2api_to_cpa(
    app: AppHandle,
    tasks: State<'_, TaskManager>,
    prepared_tasks: State<'_, PreparedTaskManager>,
    mut request: ReverseRequest,
) -> CommandResult<ReverseSummary> {
    request = request.normalized();
    let task_id = task_id_or_default(&request.task_id, "reverse");
    request.task_id = Some(task_id.clone());
    let prepared_tasks = prepared_tasks.inner().clone();
    run_managed_blocking(
        &app,
        tasks.inner(),
        task_id,
        TaskKind::Reverse,
        "CPA/Token 反导出",
        move |task_app, cancellation| {
            inner_sub2api_to_cpa_with_cancellation(
                request,
                Some(&task_app),
                Some(&cancellation),
                Some(&prepared_tasks),
            )
        },
        reverse_outcome,
    )
    .await
}

#[tauri::command]
pub(crate) async fn split_sub2api(
    app: AppHandle,
    tasks: State<'_, TaskManager>,
    prepared_tasks: State<'_, PreparedTaskManager>,
    mut request: SplitRequest,
) -> CommandResult<SplitSummary> {
    request = request.normalized();
    let task_id = task_id_or_default(&request.task_id, "split");
    request.task_id = Some(task_id.clone());
    let prepared_tasks = prepared_tasks.inner().clone();
    run_managed_blocking(
        &app,
        tasks.inner(),
        task_id,
        TaskKind::Split,
        "Sub2API 分片",
        move |task_app, cancellation| {
            inner_split_sub2api_with_cancellation(
                request,
                Some(&task_app),
                Some(&cancellation),
                Some(&prepared_tasks),
            )
        },
        split_outcome,
    )
    .await
}

#[tauri::command]
pub(crate) async fn preview_sub2api(
    app: AppHandle,
    tasks: State<'_, TaskManager>,
    prepared_tasks: State<'_, PreparedTaskManager>,
    mut request: PreviewSub2apiRequest,
) -> CommandResult<Sub2apiPreviewSummary> {
    request = request.normalized();
    let task_id = task_id_or_default(&request.task_id, "preview");
    request.task_id = Some(task_id.clone());
    let prepared_tasks = prepared_tasks.inner().clone();
    run_managed_blocking(
        &app,
        tasks.inner(),
        task_id,
        TaskKind::Preview,
        "Sub2API 预览",
        move |task_app, cancellation| {
            inner_preview_sub2api_with_cancellation(
                request,
                Some(&task_app),
                Some(&cancellation),
                Some(&prepared_tasks),
            )
        },
        preview_outcome,
    )
    .await
}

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

fn inspect_outcome(summary: &InspectSummary) -> TaskOutcome {
    TaskOutcome::new(json!({
        "total": summary.total,
        "counts": &summary.counts,
    }))
}

fn convert_outcome(summary: &ConvertSummary) -> TaskOutcome {
    let result_ref = summary
        .output_path
        .clone()
        .or_else(|| summary.part_files.first().cloned());
    TaskOutcome::new(json!({
        "input_files": summary.input_files,
        "input_contents": summary.input_contents,
        "accounts": summary.accounts,
        "duplicates_skipped": summary.duplicates_skipped,
        "skipped_invalid": summary.skipped_invalid,
        "issues": summary.issues.len(),
        "output_path": &summary.output_path,
        "part_files": &summary.part_files,
        "memory_output": summary.json_text.is_some() || !summary.part_texts.is_empty(),
    }))
    .with_result_ref(result_ref)
}

fn preflight_outcome(summary: &OutputConflictSummary) -> TaskOutcome {
    TaskOutcome::new(json!({
        "task": &summary.task,
        "checked_paths": summary.checked_paths,
        "conflicts": summary.conflicts.len(),
        "accounts": summary.accounts,
        "estimated_parts": summary.estimated_parts,
        "source_files": summary.source_files,
        "source_contents": summary.source_contents,
        "duplicates_skipped": summary.duplicates_skipped,
        "skipped_invalid": summary.skipped_invalid,
    }))
}

fn reverse_outcome(summary: &ReverseSummary) -> TaskOutcome {
    TaskOutcome::new(json!({
        "accounts": summary.accounts,
        "written": summary.written,
        "skipped": summary.skipped,
        "output_dir": &summary.output_dir,
        "batch_size": summary.batch_size,
        "batches": summary.batches,
        "batch_directories": &summary.batch_directories,
        "memory_files": summary.files.len(),
    }))
    .with_result_ref(summary.output_dir.clone())
}

fn split_outcome(summary: &SplitSummary) -> TaskOutcome {
    TaskOutcome::new(json!({
        "accounts": summary.accounts,
        "chunk_size": summary.chunk_size,
        "part_files": &summary.part_files,
        "memory_parts": summary.part_texts.len(),
    }))
    .with_result_ref(summary.part_files.first().cloned())
}

fn preview_outcome(summary: &Sub2apiPreviewSummary) -> TaskOutcome {
    TaskOutcome::new(json!({
        "accounts": summary.accounts,
        "chunk_size": summary.chunk_size,
        "estimated_parts": summary.estimated_parts,
        "source": &summary.source,
        "output_prefix": &summary.output_prefix,
        "issues": summary.issues.len(),
    }))
}

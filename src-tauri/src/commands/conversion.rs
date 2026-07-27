use super::outcomes::{
    convert_outcome, preflight_outcome, preview_outcome, reverse_outcome, split_outcome,
};
use crate::command_runner::run_managed_blocking;
use crate::conversion::{
    inner_convert_to_sub2api_with_cancellation, inner_preview_sub2api_with_cancellation,
    inner_split_sub2api_with_cancellation, inner_sub2api_to_cpa_with_cancellation,
};
use crate::conversion_plan::inner_check_output_conflicts_with_cancellation;
use crate::events::task_id_or_default;
use crate::{
    CommandResult, ConvertRequest, ConvertSummary, OutputConflictRequest, OutputConflictSummary,
    PreparedTaskManager, PreviewSub2apiRequest, ReverseRequest, ReverseSummary, SplitRequest,
    SplitSummary, Sub2apiPreviewSummary, TaskKind, TaskManager,
};
use tauri::{AppHandle, State};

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

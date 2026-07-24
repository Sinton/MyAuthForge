use crate::auth_registry::{inner_load_auth_directory, inner_move_auth_files_to_trash};
use crate::codex::inner_inspect_codex_accounts;
use crate::conversion::{
    inner_convert_to_sub2api, inner_preview_sub2api, inner_split_sub2api,
    inner_sub2api_to_cpa_with_progress,
};
use crate::conversion_plan::inner_check_output_conflicts;
use crate::{
    AuthRegistryRequest, ConvertRequest, ConvertSummary, InspectRequest, InspectSummary,
    OutputConflictRequest, OutputConflictSummary, PreviewSub2apiRequest, ReverseRequest,
    ReverseSummary, SplitRequest, SplitSummary, Sub2apiPreviewSummary, TrashMoveRequest,
    TrashMoveSummary,
};
use tauri::AppHandle;

#[tauri::command]
pub(crate) async fn load_auth_directory(
    app: AppHandle,
    request: AuthRegistryRequest,
) -> std::result::Result<InspectSummary, String> {
    inner_load_auth_directory(request, Some(&app))
        .await
        .map_err(to_error)
}

#[tauri::command]
pub(crate) fn move_auth_files_to_trash(
    request: TrashMoveRequest,
) -> std::result::Result<TrashMoveSummary, String> {
    inner_move_auth_files_to_trash(request).map_err(to_error)
}

#[tauri::command]
pub(crate) fn convert_to_sub2api(
    request: ConvertRequest,
) -> std::result::Result<ConvertSummary, String> {
    inner_convert_to_sub2api(request).map_err(to_error)
}

#[tauri::command]
pub(crate) async fn check_output_conflicts(
    request: OutputConflictRequest,
) -> std::result::Result<OutputConflictSummary, String> {
    tokio::task::spawn_blocking(move || inner_check_output_conflicts(&request))
        .await
        .map_err(|error| format!("输出路径检查任务执行失败: {error}"))?
        .map_err(to_error)
}

#[tauri::command]
pub(crate) async fn sub2api_to_cpa(
    app: AppHandle,
    request: ReverseRequest,
) -> std::result::Result<ReverseSummary, String> {
    tokio::task::spawn_blocking(move || inner_sub2api_to_cpa_with_progress(request, Some(&app)))
        .await
        .map_err(|error| format!("CPA/Token 反导出任务执行失败: {error}"))?
        .map_err(to_error)
}

#[tauri::command]
pub(crate) fn split_sub2api(request: SplitRequest) -> std::result::Result<SplitSummary, String> {
    inner_split_sub2api(request).map_err(to_error)
}

#[tauri::command]
pub(crate) fn preview_sub2api(
    request: PreviewSub2apiRequest,
) -> std::result::Result<Sub2apiPreviewSummary, String> {
    Ok(inner_preview_sub2api(request))
}

#[tauri::command]
pub(crate) async fn inspect_codex_accounts(
    app: AppHandle,
    request: InspectRequest,
) -> std::result::Result<InspectSummary, String> {
    inner_inspect_codex_accounts(request, Some(&app))
        .await
        .map_err(to_error)
}

fn to_error(error: anyhow::Error) -> String {
    format!("{error:#}")
}

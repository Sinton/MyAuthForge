use super::candidates::detect_output_conflicts;
use super::forward::convert_output_candidates_for_count;
use super::reverse::{normalized_reverse_batch_size, reverse_output_candidates_for_prepared};
use super::split::split_output_path_candidates;
use crate::conversion::effective_chunk_size;
use crate::events::{emit_task_progress, task_id_or_default, PREFLIGHT_PROGRESS_EVENT};
use crate::prepared::{
    convert_source_fingerprint, prepare_convert_source, prepare_sub2api_source,
    single_source_fingerprint, PreparedKind, PreparedTask, PreparedTaskManager,
};
use crate::tasks::ensure_task_active;
use crate::{
    ConvertRequest, DomainError, OutputConflictOperation, OutputConflictRequest,
    OutputConflictSummary, ReverseRequest, SplitRequest, TaskCancellation, TaskProgressEvent,
};
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::PathBuf;
use tauri::AppHandle;

struct ResolveContext<'a> {
    task_id: &'a str,
    app: Option<&'a AppHandle>,
    cancellation: Option<&'a TaskCancellation>,
    manager: Option<&'a PreparedTaskManager>,
    event_name: &'a str,
}

struct PreparedResolution {
    task: PreparedTask,
    prepared_task_id: Option<String>,
    cleanup: bool,
}

impl Drop for PreparedResolution {
    fn drop(&mut self) {
        if self.cleanup {
            self.task.cleanup();
        }
    }
}

#[cfg(test)]
pub(crate) fn inner_check_output_conflicts(
    request: &OutputConflictRequest,
) -> Result<OutputConflictSummary> {
    inner_check_output_conflicts_with_cancellation(request, None, None, None)
}

pub(crate) fn inner_check_output_conflicts_with_cancellation(
    request: &OutputConflictRequest,
    app: Option<&AppHandle>,
    cancellation: Option<&TaskCancellation>,
    prepared_tasks: Option<&PreparedTaskManager>,
) -> Result<OutputConflictSummary> {
    ensure_task_active(cancellation)?;
    let task_id = task_id_or_default(&request.task_id, "preflight");
    emit_task_progress(
        app,
        PREFLIGHT_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id: task_id.clone(),
            phase: "planning".into(),
            processed: 0,
            total: 1,
            counts: BTreeMap::new(),
            message: "正在解析来源并计算输出路径".into(),
            performance: None,
        },
    );

    let context = ResolveContext {
        task_id: &task_id,
        app,
        cancellation,
        manager: prepared_tasks,
        event_name: PREFLIGHT_PROGRESS_EVENT,
    };
    let summary = if let Some(operation) = &request.operation {
        match operation {
            OutputConflictOperation::ConvertToSub2api(request) => {
                let mut request = request.clone().normalized();
                request.task_id = Some(task_id.clone());
                check_convert_output_conflicts(request, &context)
            }
            OutputConflictOperation::Sub2apiToCpa(request) => {
                check_reverse_output_conflicts(request.clone().normalized(), &context)
            }
            OutputConflictOperation::SplitSub2api(request) => {
                check_split_output_conflicts(request.clone().normalized(), &context)
            }
        }
    } else {
        check_legacy_operation(request, &context)
    }?;

    ensure_task_active(cancellation)?;
    emit_task_progress(
        app,
        PREFLIGHT_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id,
            phase: "completed".into(),
            processed: 1,
            total: 1,
            counts: BTreeMap::from([("conflicts".into(), summary.conflicts.len())]),
            message: format!("输出预检完成：发现 {} 个冲突", summary.conflicts.len()),
            performance: None,
        },
    );
    Ok(summary)
}

fn check_legacy_operation(
    request: &OutputConflictRequest,
    context: &ResolveContext<'_>,
) -> Result<OutputConflictSummary> {
    match request.task.as_str() {
        "convert_to_sub2api" | "convert" => {
            let mut request = request
                .convert
                .as_ref()
                .ok_or_else(|| {
                    DomainError::validation(
                        "convert_preflight_request_missing",
                        "缺少 convert 覆盖预检参数",
                    )
                })?
                .clone()
                .normalized();
            request.task_id = Some(context.task_id.to_string());
            check_convert_output_conflicts(request, context)
        }
        "sub2api_to_cpa" | "reverse" => {
            let request = request.reverse.as_ref().ok_or_else(|| {
                DomainError::validation(
                    "reverse_preflight_request_missing",
                    "缺少 reverse 覆盖预检参数",
                )
            })?;
            check_reverse_output_conflicts(request.clone().normalized(), context)
        }
        "split_sub2api" | "split" => {
            let request = request.split.as_ref().ok_or_else(|| {
                DomainError::validation(
                    "split_preflight_request_missing",
                    "缺少 split 覆盖预检参数",
                )
            })?;
            check_split_output_conflicts(request.clone().normalized(), context)
        }
        other => Err(DomainError::validation(
            "unknown_preflight_operation",
            format!("未知覆盖预检任务: {other}"),
        )
        .into()),
    }
}

fn check_convert_output_conflicts(
    request: ConvertRequest,
    context: &ResolveContext<'_>,
) -> Result<OutputConflictSummary> {
    let resolved = resolve_convert_prepared(&request, context)?;
    let accounts = resolved.task.accounts;
    let mut summary = detect_output_conflicts(
        "convert_to_sub2api",
        convert_output_candidates_for_count(&request, accounts)?,
    )?;
    summary.accounts = Some(accounts);
    summary.source_files = Some(resolved.task.source_files);
    summary.source_contents = Some(resolved.task.source_contents);
    summary.duplicates_skipped = Some(resolved.task.duplicates_skipped);
    summary.skipped_invalid = Some(resolved.task.skipped_invalid);
    summary.prepared_task_id = resolved.prepared_task_id.clone();
    summary.estimated_parts = request
        .chunk_size
        .map(|size| effective_chunk_size(Some(size)))
        .map(|size| accounts.div_ceil(size));
    Ok(summary)
}

fn check_reverse_output_conflicts(
    request: ReverseRequest,
    context: &ResolveContext<'_>,
) -> Result<OutputConflictSummary> {
    ensure_task_active(context.cancellation)?;
    let resolved = resolve_sub2api_prepared(
        request.prepared_task_id.as_deref(),
        request.input_path.as_deref(),
        request.json_content.as_deref(),
        context,
    )?;
    let batch_size = normalized_reverse_batch_size(request.batch_size);
    let candidates = reverse_output_candidates_for_prepared(
        &resolved.task,
        request.output_dir.as_deref(),
        batch_size,
    )?;
    ensure_task_active(context.cancellation)?;
    let mut summary = detect_output_conflicts("sub2api_to_cpa", candidates)?;
    summary.accounts = Some(resolved.task.accounts);
    summary.source_files = Some(resolved.task.source_files);
    summary.source_contents = Some(resolved.task.source_contents);
    summary.duplicates_skipped = Some(0);
    summary.skipped_invalid = Some(resolved.task.skipped_invalid);
    summary.estimated_parts = batch_size.map(|size| resolved.task.accounts.div_ceil(size));
    summary.prepared_task_id = resolved.prepared_task_id.clone();
    Ok(summary)
}

fn check_split_output_conflicts(
    request: SplitRequest,
    context: &ResolveContext<'_>,
) -> Result<OutputConflictSummary> {
    ensure_task_active(context.cancellation)?;
    if request.chunk_size == 0 {
        return Err(DomainError::validation("invalid_chunk_size", "分片大小必须大于 0").into());
    }
    let resolved = resolve_sub2api_prepared(
        request.prepared_task_id.as_deref(),
        request.input_path.as_deref(),
        request.json_content.as_deref(),
        context,
    )?;
    let chunk_size = effective_chunk_size(Some(request.chunk_size));
    let candidates = request
        .output_prefix
        .as_ref()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
        .map(|prefix| {
            split_output_path_candidates(
                prefix,
                resolved.task.accounts,
                chunk_size,
                "Sub2API 分片文件",
            )
        })
        .unwrap_or_default();
    let mut summary = detect_output_conflicts("split_sub2api", candidates)?;
    summary.accounts = Some(resolved.task.accounts);
    summary.source_files = Some(resolved.task.source_files);
    summary.source_contents = Some(resolved.task.source_contents);
    summary.duplicates_skipped = Some(0);
    summary.skipped_invalid = Some(resolved.task.skipped_invalid);
    summary.estimated_parts = Some(resolved.task.accounts.div_ceil(chunk_size));
    summary.prepared_task_id = resolved.prepared_task_id.clone();
    Ok(summary)
}

fn resolve_convert_prepared(
    request: &ConvertRequest,
    context: &ResolveContext<'_>,
) -> Result<PreparedResolution> {
    let fingerprint = convert_source_fingerprint(request);
    if let (Some(manager), Some(id)) = (context.manager, request.prepared_task_id.as_deref()) {
        return Ok(PreparedResolution {
            task: manager.get(id, PreparedKind::Convert, fingerprint)?,
            prepared_task_id: Some(id.to_string()),
            cleanup: false,
        });
    }
    let task = prepare_convert_source(
        request,
        context.app,
        context.cancellation,
        context.event_name,
    )?;
    store_or_cleanup(task, PreparedKind::Convert, fingerprint, context)
}

fn resolve_sub2api_prepared(
    prepared_task_id: Option<&str>,
    input_path: Option<&str>,
    json_content: Option<&str>,
    context: &ResolveContext<'_>,
) -> Result<PreparedResolution> {
    let fingerprint = single_source_fingerprint(input_path, json_content);
    if let (Some(manager), Some(id)) = (context.manager, prepared_task_id) {
        return Ok(PreparedResolution {
            task: manager.get(id, PreparedKind::Sub2api, fingerprint)?,
            prepared_task_id: Some(id.to_string()),
            cleanup: false,
        });
    }
    let task = prepare_sub2api_source(
        input_path,
        json_content,
        context.task_id,
        context.app,
        context.cancellation,
        context.event_name,
    )?;
    store_or_cleanup(task, PreparedKind::Sub2api, fingerprint, context)
}

fn store_or_cleanup(
    task: PreparedTask,
    kind: PreparedKind,
    fingerprint: u64,
    context: &ResolveContext<'_>,
) -> Result<PreparedResolution> {
    if let Some(manager) = context.manager {
        let id = manager.insert(task, context.task_id)?;
        Ok(PreparedResolution {
            task: manager.get(&id, kind, fingerprint)?,
            prepared_task_id: Some(id),
            cleanup: false,
        })
    } else {
        Ok(PreparedResolution {
            task,
            prepared_task_id: None,
            cleanup: true,
        })
    }
}

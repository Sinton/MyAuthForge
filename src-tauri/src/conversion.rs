mod preview;
mod reverse;

#[cfg(test)]
pub(crate) use preview::inner_preview_sub2api;
pub(crate) use preview::inner_preview_sub2api_with_cancellation;
#[cfg(test)]
pub(crate) use reverse::inner_sub2api_to_cpa;
pub(crate) use reverse::inner_sub2api_to_cpa_with_cancellation;

use crate::conversion_plan::{
    convert_output_candidates_for_count, ensure_no_output_conflicts, split_output_path_candidates,
};
use crate::events::{
    emit_task_progress, task_id_or_default, CONVERT_PROGRESS_EVENT, SPLIT_PROGRESS_EVENT,
};
use crate::output_writer::{
    write_sub2api_chunks, write_sub2api_document_to_path, write_sub2api_document_to_string,
    OutputProgress,
};
use crate::prepared::{
    convert_source_fingerprint, prepare_convert_source, prepare_sub2api_source,
    single_source_fingerprint, PreparedKind, PreparedTask, PreparedTaskManager,
};
use crate::tasks::ensure_task_active;
use crate::transaction::WriteTransaction;
use crate::{
    ConvertRequest, ConvertSummary, DomainError, SplitRequest, SplitSummary, TaskCancellation,
    TaskProgressEvent, DEFAULT_CHUNK_SIZE, MAX_CHUNK_SIZE, MAX_IN_MEMORY_CONVERT_ACCOUNTS,
};
use anyhow::Result;
use chrono::Utc;
use std::path::PathBuf;
use tauri::AppHandle;

pub(crate) fn effective_chunk_size(chunk_size: Option<usize>) -> usize {
    chunk_size
        .filter(|size| *size > 0)
        .unwrap_or(DEFAULT_CHUNK_SIZE)
        .min(MAX_CHUNK_SIZE)
}

#[cfg(test)]
pub(crate) fn inner_convert_to_sub2api(request: ConvertRequest) -> Result<ConvertSummary> {
    inner_convert_to_sub2api_with_cancellation(request, None, None, None)
}

pub(crate) fn inner_convert_to_sub2api_with_cancellation(
    request: ConvertRequest,
    app: Option<&AppHandle>,
    cancellation: Option<&TaskCancellation>,
    prepared_tasks: Option<&PreparedTaskManager>,
) -> Result<ConvertSummary> {
    ensure_task_active(cancellation)?;
    let task_id = task_id_or_default(&request.task_id, "convert");
    let prepared = take_or_prepare_convert(&request, app, cancellation, prepared_tasks)?;
    let result = run_convert_output(&request, &prepared, &task_id, app, cancellation);
    prepared.cleanup();
    result
}

fn run_convert_output(
    request: &ConvertRequest,
    prepared: &PreparedTask,
    task_id: &str,
    app: Option<&AppHandle>,
    cancellation: Option<&TaskCancellation>,
) -> Result<ConvertSummary> {
    let accounts_len = prepared.accounts;
    ensure_task_active(cancellation)?;
    ensure_no_output_conflicts(
        "convert_to_sub2api",
        convert_output_candidates_for_count(request, accounts_len)?,
        request.overwrite_existing,
    )?;
    let split_requested = request.chunk_size.is_some();
    let writes_main_file = !split_requested
        && request
            .output_path
            .as_ref()
            .is_some_and(|path| !path.trim().is_empty());
    if !split_requested && !writes_main_file && accounts_len > MAX_IN_MEMORY_CONVERT_ACCOUNTS {
        return Err(DomainError::validation(
            "convert_memory_limit_exceeded",
            format!(
                "检测到 {accounts_len} 个账号；页面 JSON 最多支持 {MAX_IN_MEMORY_CONVERT_ACCOUNTS} 个账号，请改用单个文件或分片文件输出"
            ),
        )
        .into());
    }

    let exported_at = Utc::now().to_rfc3339();
    let progress = OutputProgress {
        app,
        event_name: CONVERT_PROGRESS_EVENT,
        task_id,
        cancellation,
    };
    let mut output_path = None;
    let mut json_text = None;
    let mut part_files = Vec::new();
    let mut part_texts = Vec::new();
    let mut transaction = WriteTransaction::new(task_id);

    if split_requested {
        let prefix = request
            .output_prefix
            .as_ref()
            .filter(|value| !value.trim().is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| {
                DomainError::validation(
                    "chunk_output_path_required",
                    "分片输出需要选择输出文件位置",
                )
            })?;
        let split = write_sub2api_chunks(
            prepared,
            &exported_at,
            effective_chunk_size(request.chunk_size),
            Some(&prefix),
            &progress,
            &mut transaction,
        )?;
        part_files = split.part_files;
        part_texts = split.part_texts;
    } else if let Some(path) = request
        .output_path
        .as_ref()
        .filter(|path| !path.trim().is_empty())
        .map(PathBuf::from)
    {
        write_sub2api_document_to_path(prepared, &exported_at, &path, &progress, &mut transaction)?;
        output_path = Some(path.display().to_string());
    } else {
        json_text = Some(write_sub2api_document_to_string(
            prepared,
            &exported_at,
            &progress,
        )?);
    }
    ensure_task_active(cancellation)?;
    transaction.commit()?;

    emit_task_progress(
        app,
        CONVERT_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id: task_id.into(),
            phase: "completed".into(),
            processed: accounts_len,
            total: accounts_len,
            counts: std::collections::BTreeMap::from([
                ("accounts".into(), accounts_len),
                ("parts".into(), part_files.len()),
                ("duplicates_skipped".into(), prepared.duplicates_skipped),
                ("skipped_invalid".into(), prepared.skipped_invalid),
            ]),
            message: format!("账号合并完成：输出 {accounts_len} 个账号"),
            performance: None,
        },
    );

    Ok(ConvertSummary {
        input_files: prepared.source_files,
        input_contents: prepared.source_contents,
        accounts: accounts_len,
        duplicates_skipped: prepared.duplicates_skipped,
        skipped_invalid: prepared.skipped_invalid,
        issues: prepared.issues.clone(),
        output_path,
        json_text,
        part_files,
        part_texts,
    })
}

#[cfg(test)]
pub(crate) fn inner_split_sub2api(request: SplitRequest) -> Result<SplitSummary> {
    inner_split_sub2api_with_cancellation(request, None, None, None)
}

pub(crate) fn inner_split_sub2api_with_cancellation(
    request: SplitRequest,
    app: Option<&AppHandle>,
    cancellation: Option<&TaskCancellation>,
    prepared_tasks: Option<&PreparedTaskManager>,
) -> Result<SplitSummary> {
    ensure_task_active(cancellation)?;
    if request.chunk_size == 0 {
        return Err(DomainError::validation("invalid_chunk_size", "分片大小必须大于 0").into());
    }
    let task_id = task_id_or_default(&request.task_id, "split");
    let prepared = take_or_prepare_sub2api(
        request.prepared_task_id.as_deref(),
        request.input_path.as_deref(),
        request.json_content.as_deref(),
        &task_id,
        app,
        cancellation,
        prepared_tasks,
        SPLIT_PROGRESS_EVENT,
    )?;
    let result = run_split_output(&request, &prepared, &task_id, app, cancellation);
    prepared.cleanup();
    result
}

fn run_split_output(
    request: &SplitRequest,
    prepared: &PreparedTask,
    task_id: &str,
    app: Option<&AppHandle>,
    cancellation: Option<&TaskCancellation>,
) -> Result<SplitSummary> {
    let chunk_size = effective_chunk_size(Some(request.chunk_size));
    let output_prefix = request
        .output_prefix
        .as_ref()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from);
    if output_prefix.is_none() && prepared.accounts > MAX_IN_MEMORY_CONVERT_ACCOUNTS {
        return Err(DomainError::validation(
            "split_memory_limit_exceeded",
            format!(
                "检测到 {} 个账号；内存分片最多支持 {} 个账号，请选择输出文件位置",
                prepared.accounts, MAX_IN_MEMORY_CONVERT_ACCOUNTS
            ),
        )
        .into());
    }
    ensure_no_output_conflicts(
        "split_sub2api",
        output_prefix
            .clone()
            .map(|prefix| {
                split_output_path_candidates(
                    prefix,
                    prepared.accounts,
                    chunk_size,
                    "Sub2API 分片文件",
                )
            })
            .unwrap_or_default(),
        request.overwrite_existing,
    )?;
    ensure_task_active(cancellation)?;
    let progress = OutputProgress {
        app,
        event_name: SPLIT_PROGRESS_EVENT,
        task_id,
        cancellation,
    };
    let mut transaction = WriteTransaction::new(task_id);
    let split = write_sub2api_chunks(
        prepared,
        &Utc::now().to_rfc3339(),
        chunk_size,
        output_prefix.as_deref(),
        &progress,
        &mut transaction,
    )?;
    ensure_task_active(cancellation)?;
    transaction.commit()?;
    emit_task_progress(
        app,
        SPLIT_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id: task_id.into(),
            phase: "completed".into(),
            processed: prepared.accounts,
            total: prepared.accounts,
            counts: std::collections::BTreeMap::from([
                ("accounts".into(), prepared.accounts),
                (
                    "parts".into(),
                    split.part_files.len() + split.part_texts.len(),
                ),
            ]),
            message: format!(
                "分片完成：{} 个账号，{} 个分片",
                prepared.accounts,
                split.part_files.len() + split.part_texts.len()
            ),
            performance: None,
        },
    );
    Ok(SplitSummary {
        accounts: prepared.accounts,
        chunk_size,
        part_files: split.part_files,
        part_texts: split.part_texts,
    })
}

fn take_or_prepare_convert(
    request: &ConvertRequest,
    app: Option<&AppHandle>,
    cancellation: Option<&TaskCancellation>,
    prepared_tasks: Option<&PreparedTaskManager>,
) -> Result<PreparedTask> {
    let fingerprint = convert_source_fingerprint(request);
    if let (Some(manager), Some(id)) = (prepared_tasks, request.prepared_task_id.as_deref()) {
        return manager.take(id, PreparedKind::Convert, fingerprint);
    }
    prepare_convert_source(request, app, cancellation, CONVERT_PROGRESS_EVENT)
}

#[allow(clippy::too_many_arguments)]
fn take_or_prepare_sub2api(
    prepared_task_id: Option<&str>,
    input_path: Option<&str>,
    json_content: Option<&str>,
    task_id: &str,
    app: Option<&AppHandle>,
    cancellation: Option<&TaskCancellation>,
    prepared_tasks: Option<&PreparedTaskManager>,
    event_name: &str,
) -> Result<PreparedTask> {
    let fingerprint = single_source_fingerprint(input_path, json_content);
    if let (Some(manager), Some(id)) = (prepared_tasks, prepared_task_id) {
        return manager.take(id, PreparedKind::Sub2api, fingerprint);
    }
    prepare_sub2api_source(
        input_path,
        json_content,
        task_id,
        app,
        cancellation,
        event_name,
    )
}

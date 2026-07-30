mod probe;
mod types;

use probe::inspect_one_account;
#[cfg(test)]
pub(crate) use probe::inspect_one_account_with_urls;
pub(crate) use types::{CodexClassification, DiagnosticInfo, UsageWindows};

use crate::auth::{
    invalid_inline_auth_record, is_codex_provider, mark_invalid_record, parse_token_json,
    result_from_record,
};
use crate::auth_registry::{
    apply_duplicate_marker, load_group_for_record, parse_auth_registry_entries_chunk,
};
use crate::events::{
    auth_registry_batch_size, emit_inspect_result_batch, emit_task_progress,
    inspect_result_batch_size, observe_task_workload, task_id_or_default, INSPECT_PROGRESS_EVENT,
};
use crate::filesystem::collect_json_files;
use crate::inspect_cache::InspectResultCache;
use crate::tasks::ensure_task_active;
use crate::{
    AuthFileRecord, DomainError, InspectRequest, InspectResultBatchEvent, InspectSummary,
    TaskCancellation, TaskProgressEvent,
};
use anyhow::Result;
use chrono::Utc;
use futures::stream::{self, StreamExt};
use reqwest::{Client, Proxy};
use std::collections::BTreeMap;
use std::time::Duration;
use tauri::AppHandle;

pub(crate) async fn inner_inspect_codex_accounts_with_cancellation(
    request: InspectRequest,
    app: Option<&AppHandle>,
    cancellation: Option<&TaskCancellation>,
    result_cache: Option<&InspectResultCache>,
) -> Result<InspectSummary> {
    ensure_task_active(cancellation)?;
    let now = Utc::now();
    let task_id = task_id_or_default(&request.task_id, "inspect");
    let batch_size = inspect_result_batch_size(request.batch_size);
    let source_files = collect_json_files(&request.input_paths, request.recursive)?;
    let registry_total = source_files.len();
    let mut registry_processed = 0usize;
    let mut registry_counts = BTreeMap::new();
    let mut seen = BTreeMap::new();
    let mut entries = Vec::new();

    emit_task_progress(
        app,
        INSPECT_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id: task_id.clone(),
            phase: "registry".into(),
            processed: registry_processed,
            total: registry_total,
            counts: registry_counts.clone(),
            message: format!("准备解析 {registry_total} 个认证 JSON"),
            performance: None,
        },
    );

    for chunk in source_files.chunks(auth_registry_batch_size(None)) {
        ensure_task_active(cancellation)?;
        let active = chunk.len().min(crate::AUTH_REGISTRY_PARSE_CONCURRENCY);
        observe_task_workload(
            app,
            &task_id,
            active,
            registry_total.saturating_sub(registry_processed + active),
        );
        let parsed_entries = parse_auth_registry_entries_chunk(chunk.to_vec(), now, true).await?;
        ensure_task_active(cancellation)?;
        for mut entry in parsed_entries {
            apply_duplicate_marker(&mut entry.record, &mut seen);
            let (group, _) = load_group_for_record(&entry.record);
            *registry_counts.entry(group).or_insert(0usize) += 1;
            registry_processed += 1;
            entries.push(entry);
        }
        emit_task_progress(
            app,
            INSPECT_PROGRESS_EVENT,
            TaskProgressEvent {
                task_id: task_id.clone(),
                phase: "registry".into(),
                processed: registry_processed,
                total: registry_total,
                counts: registry_counts.clone(),
                message: format!("已解析 {registry_processed}/{registry_total} 个认证 JSON"),
                performance: None,
            },
        );
    }

    let mut tokens = Vec::new();
    let mut preflight_results = Vec::new();

    for entry in entries {
        ensure_task_active(cancellation)?;
        match preflight_group_for_record(&entry.record) {
            Some((group, reason)) => {
                preflight_results.push(result_from_record(entry.record, group, None, reason, None));
            }
            None => {
                let Some(content) = entry.content else {
                    preflight_results.push(result_from_record(
                        entry.record,
                        "invalid".into(),
                        None,
                        "认证文件内容不可用".into(),
                        None,
                    ));
                    continue;
                };
                match parse_token_json(&content, &entry.record.path, now) {
                    Ok(parsed) => tokens.push(parsed),
                    Err(error) => {
                        let reason = error.to_string();
                        if entry.record.status == "expired" {
                            preflight_results.push(result_from_record(
                                entry.record,
                                "expired".into(),
                                None,
                                reason,
                                None,
                            ));
                        } else {
                            preflight_results.push(result_from_record(
                                mark_invalid_record(entry.record, reason.clone()),
                                "invalid".into(),
                                None,
                                reason,
                                None,
                            ));
                        }
                    }
                }
            }
        }
    }

    for item in &request.json_contents {
        ensure_task_active(cancellation)?;
        match parse_token_json(&item.content, &item.name, now) {
            Ok(parsed) => tokens.push(parsed),
            Err(error) => preflight_results.push(result_from_record(
                invalid_inline_auth_record(&item.name, error.to_string()),
                "invalid".into(),
                None,
                error.to_string(),
                None,
            )),
        }
    }

    let total = preflight_results.len() + tokens.len();
    let collect_results = !request.stream_results_only.unwrap_or(false) || app.is_none();
    let emit_result_batches = request.emit_result_batches.unwrap_or(true);
    let mut counts = BTreeMap::new();
    let mut processed = 0usize;
    let mut results = Vec::new();

    emit_task_progress(
        app,
        INSPECT_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id: task_id.clone(),
            phase: "preflight".into(),
            processed,
            total,
            counts: counts.clone(),
            message: format!("已准备 {total} 个巡检候选"),
            performance: None,
        },
    );

    for chunk in preflight_results.chunks(batch_size) {
        ensure_task_active(cancellation)?;
        let batch = chunk.to_vec();
        for result in &batch {
            *counts.entry(result.group.clone()).or_insert(0usize) += 1;
        }
        processed += batch.len();
        if collect_results {
            results.extend(batch.clone());
        }
        if let Some(cache) = result_cache {
            cache.append(&task_id, &batch)?;
        }
        if emit_result_batches {
            emit_inspect_result_batch(
                app,
                InspectResultBatchEvent {
                    task_id: task_id.clone(),
                    processed,
                    total,
                    counts: counts.clone(),
                    results: batch,
                    message: format!("已完成预检 {processed}/{total} 个账号"),
                },
            );
        }
        emit_task_progress(
            app,
            INSPECT_PROGRESS_EVENT,
            TaskProgressEvent {
                task_id: task_id.clone(),
                phase: "inspecting".into(),
                processed,
                total,
                counts: counts.clone(),
                message: format!("已完成 {processed}/{total} 个账号"),
                performance: None,
            },
        );
    }

    let concurrency = request.concurrency.unwrap_or(8).clamp(1, 64);
    let threshold = request.threshold_percent.unwrap_or(100.0);
    let timeout = Duration::from_secs(request.timeout_secs.unwrap_or(15).clamp(3, 180));
    let mut builder = Client::builder()
        .timeout(timeout)
        .user_agent("codex_cli_rs/0.76.0 (Tauri Sub2API Forge)");
    if let Some(proxy) = request
        .proxy
        .as_ref()
        .filter(|value| !value.trim().is_empty())
    {
        builder = builder.proxy(Proxy::all(proxy)?);
    }
    let client = builder.build()?;

    let token_count = tokens.len();
    let active = token_count.min(concurrency);
    observe_task_workload(app, &task_id, active, token_count.saturating_sub(active));
    let mut inspected_stream = stream::iter(tokens.into_iter().map(|token| {
        let client = client.clone();
        async move { inspect_one_account(&client, token, threshold).await }
    }))
    .buffer_unordered(concurrency);
    let mut batch = Vec::new();

    loop {
        let next = if let Some(cancellation) = cancellation {
            tokio::select! {
                _ = cancellation.cancelled() => return Err(DomainError::cancelled().into()),
                result = inspected_stream.next() => result,
            }
        } else {
            inspected_stream.next().await
        };
        let Some(result) = next else {
            break;
        };
        *counts.entry(result.group.clone()).or_insert(0usize) += 1;
        processed += 1;
        if collect_results {
            results.push(result.clone());
        }
        batch.push(result);
        emit_task_progress(
            app,
            INSPECT_PROGRESS_EVENT,
            TaskProgressEvent {
                task_id: task_id.clone(),
                phase: "inspecting".into(),
                processed,
                total,
                counts: counts.clone(),
                message: format!("已完成 {processed}/{total} 个账号"),
                performance: None,
            },
        );
        if batch.len() >= batch_size {
            let completed_batch = std::mem::take(&mut batch);
            if let Some(cache) = result_cache {
                cache.append(&task_id, &completed_batch)?;
            }
            if emit_result_batches {
                emit_inspect_result_batch(
                    app,
                    InspectResultBatchEvent {
                        task_id: task_id.clone(),
                        processed,
                        total,
                        counts: counts.clone(),
                        results: completed_batch,
                        message: format!("已巡检 {processed}/{total} 个账号"),
                    },
                );
            }
        }
    }

    if !batch.is_empty() {
        let completed_batch = std::mem::take(&mut batch);
        if let Some(cache) = result_cache {
            cache.append(&task_id, &completed_batch)?;
        }
        if emit_result_batches {
            emit_inspect_result_batch(
                app,
                InspectResultBatchEvent {
                    task_id: task_id.clone(),
                    processed,
                    total,
                    counts: counts.clone(),
                    results: completed_batch,
                    message: format!("已巡检 {processed}/{total} 个账号"),
                },
            );
        }
    }

    emit_task_progress(
        app,
        INSPECT_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id,
            phase: "completed".into(),
            processed,
            total,
            counts: counts.clone(),
            message: format!("本机巡检已完成：{processed}/{total} 个账号"),
            performance: None,
        },
    );

    Ok(InspectSummary {
        total,
        results,
        counts,
    })
}

fn preflight_group_for_record(record: &AuthFileRecord) -> Option<(String, String)> {
    match record.status.as_str() {
        "ready" if is_codex_provider(&record.provider) => None,
        "ready" => Some((
            "invalid".into(),
            format!("不支持的 provider: {}", record.provider),
        )),
        "disabled" => Some(("disabled".into(), "认证文件已禁用，默认跳过巡检".into())),
        "expired" if is_codex_provider(&record.provider) => None,
        "expired" => Some(("expired".into(), "认证元数据已过期，需要重新登录".into())),
        "duplicate" => Some(("duplicate".into(), record.status_message.clone())),
        "invalid" => Some(("invalid".into(), record.status_message.clone())),
        _ => Some(("invalid".into(), record.status_message.clone())),
    }
}

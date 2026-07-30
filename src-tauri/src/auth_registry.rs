use crate::auth::{
    auth_record_from_value, duplicate_key, duplicate_status_message, file_info, invalid_auth_record,
};
use crate::events::{
    auth_registry_batch_size, emit_task_progress, observe_task_workload, task_id_or_default,
    AUTH_REGISTRY_PROGRESS_EVENT,
};
use crate::filesystem::{collect_json_files, is_json_file, unique_trash_destination};
use crate::tasks::ensure_task_active;
use crate::{
    AuthFileRecord, AuthRegistryRequest, DomainError, InspectSummary, TaskCancellation,
    TaskProgressEvent, TrashMoveItem, TrashMoveRequest, TrashMoveSummary,
    AUTH_REGISTRY_PARSE_CONCURRENCY,
};
use anyhow::Result;
use chrono::{DateTime, Utc};
use futures::stream::{self, StreamExt};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use tauri::AppHandle;

#[derive(Debug, Clone)]
pub(crate) struct LocalAuthEntry {
    pub(crate) record: AuthFileRecord,
    pub(crate) content: Option<String>,
}

#[cfg(test)]
pub(crate) async fn inner_load_auth_directory(
    request: AuthRegistryRequest,
    app: Option<&AppHandle>,
) -> Result<InspectSummary> {
    inner_load_auth_directory_with_cancellation(request, app, None).await
}

pub(crate) async fn inner_load_auth_directory_with_cancellation(
    request: AuthRegistryRequest,
    app: Option<&AppHandle>,
    cancellation: Option<&TaskCancellation>,
) -> Result<InspectSummary> {
    ensure_task_active(cancellation)?;
    let task_id = task_id_or_default(&request.task_id, "auth-registry");
    let batch_size = auth_registry_batch_size(request.batch_size);
    let source_files = collect_json_files(&[request.input_path], request.recursive)?;
    let total = source_files.len();
    let mut counts = BTreeMap::new();
    let mut seen = BTreeMap::new();
    let now = Utc::now();
    let mut processed = 0usize;

    emit_task_progress(
        app,
        AUTH_REGISTRY_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id: task_id.clone(),
            phase: "loading".into(),
            processed,
            total,
            counts: counts.clone(),
            message: format!("准备加载 {total} 个认证 JSON"),
            performance: None,
        },
    );

    for chunk in source_files.chunks(batch_size) {
        ensure_task_active(cancellation)?;
        let active = chunk.len().min(AUTH_REGISTRY_PARSE_CONCURRENCY);
        observe_task_workload(
            app,
            &task_id,
            active,
            total.saturating_sub(processed + active),
        );
        let entries = parse_auth_registry_entries_chunk(chunk.to_vec(), now, false).await?;
        ensure_task_active(cancellation)?;
        for mut entry in entries {
            apply_duplicate_marker(&mut entry.record, &mut seen);
            let (group, _) = load_group_for_record(&entry.record);
            *counts.entry(group).or_insert(0usize) += 1;
            processed += 1;
        }

        emit_task_progress(
            app,
            AUTH_REGISTRY_PROGRESS_EVENT,
            TaskProgressEvent {
                task_id: task_id.clone(),
                phase: "loading".into(),
                processed,
                total,
                counts: counts.clone(),
                message: format!("已加载 {processed}/{total} 个认证 JSON"),
                performance: None,
            },
        );
    }

    emit_task_progress(
        app,
        AUTH_REGISTRY_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id,
            phase: "completed".into(),
            processed,
            total,
            counts: counts.clone(),
            message: format!("本地 Auth Registry 已加载：{total} 个认证文件"),
            performance: None,
        },
    );

    Ok(InspectSummary {
        total,
        results: Vec::new(),
        counts,
    })
}

pub(crate) fn inner_move_auth_files_to_trash(
    request: TrashMoveRequest,
) -> Result<TrashMoveSummary> {
    if request.trash_dir.trim().is_empty() {
        return Err(
            DomainError::validation("trash_directory_required", "废纸箱目录不能为空").into(),
        );
    }

    let trash_dir = PathBuf::from(&request.trash_dir);
    fs::create_dir_all(&trash_dir).map_err(|error| {
        DomainError::io(
            "trash_directory_create_failed",
            format!("创建废纸箱目录失败: {}", trash_dir.display()),
        )
        .with_source(error)
    })?;
    let trash_canonical = trash_dir.canonicalize().unwrap_or(trash_dir.clone());
    let mut results = Vec::new();
    let mut moved = 0usize;
    let mut skipped = 0usize;

    for source_text in request.paths.iter().filter(|path| !path.trim().is_empty()) {
        let source = PathBuf::from(source_text);
        let source_display = source.display().to_string();

        if !source.exists() {
            skipped += 1;
            results.push(TrashMoveItem {
                source: source_display,
                destination: None,
                status: "skipped".into(),
                message: "文件不存在，已跳过".into(),
            });
            continue;
        }
        if !source.is_file() {
            skipped += 1;
            results.push(TrashMoveItem {
                source: source_display,
                destination: None,
                status: "skipped".into(),
                message: "不是文件，已跳过".into(),
            });
            continue;
        }
        if !is_json_file(&source) {
            skipped += 1;
            results.push(TrashMoveItem {
                source: source_display,
                destination: None,
                status: "skipped".into(),
                message: "不是 JSON 认证文件，已跳过".into(),
            });
            continue;
        }

        let source_canonical = source.canonicalize().unwrap_or(source.clone());
        if source_canonical.starts_with(&trash_canonical) {
            skipped += 1;
            results.push(TrashMoveItem {
                source: source_display,
                destination: None,
                status: "skipped".into(),
                message: "文件已在废纸箱目录中".into(),
            });
            continue;
        }

        let destination = unique_trash_destination(&trash_dir, &source);
        match fs::rename(&source, &destination) {
            Ok(()) => {
                moved += 1;
                results.push(TrashMoveItem {
                    source: source_display,
                    destination: Some(destination.display().to_string()),
                    status: "moved".into(),
                    message: "已移动到废纸箱".into(),
                });
            }
            Err(error) => {
                skipped += 1;
                results.push(TrashMoveItem {
                    source: source_display,
                    destination: Some(destination.display().to_string()),
                    status: "skipped".into(),
                    message: format!("移动失败: {error}"),
                });
            }
        }
    }

    Ok(TrashMoveSummary {
        requested: request.paths.len(),
        moved,
        skipped,
        trash_dir: trash_dir.display().to_string(),
        results,
    })
}

#[cfg(test)]
pub(crate) fn build_auth_registry(
    input_paths: &[String],
    recursive: bool,
    now: DateTime<Utc>,
    keep_content: bool,
) -> Result<Vec<LocalAuthEntry>> {
    let source_files = collect_json_files(input_paths, recursive)?;
    let mut entries = Vec::new();
    let mut seen: BTreeMap<String, String> = BTreeMap::new();

    for path in source_files {
        let mut entry = parse_auth_registry_entry(path, now, keep_content);
        apply_duplicate_marker(&mut entry.record, &mut seen);
        entries.push(entry);
    }

    Ok(entries)
}

fn parse_auth_registry_entry(
    path: PathBuf,
    now: DateTime<Utc>,
    keep_content: bool,
) -> LocalAuthEntry {
    let source = path.display().to_string();
    let file_info = file_info(&path);
    match fs::read_to_string(&path) {
        Ok(content) => match serde_json::from_str::<Value>(&content) {
            Ok(value) => LocalAuthEntry {
                record: auth_record_from_value(&value, &source, &path, file_info, now),
                content: keep_content.then_some(content),
            },
            Err(error) => LocalAuthEntry {
                record: invalid_auth_record(
                    &source,
                    &path,
                    file_info,
                    format!("JSON 解析失败: {error}"),
                ),
                content: keep_content.then_some(content),
            },
        },
        Err(error) => LocalAuthEntry {
            record: invalid_auth_record(&source, &path, file_info, format!("读取失败: {error}")),
            content: None,
        },
    }
}

pub(crate) async fn parse_auth_registry_entries_chunk(
    paths: Vec<PathBuf>,
    now: DateTime<Utc>,
    keep_content: bool,
) -> Result<Vec<LocalAuthEntry>> {
    let mut indexed = stream::iter(
        paths
            .into_iter()
            .enumerate()
            .map(|(index, path)| async move {
                let entry = tokio::task::spawn_blocking(move || {
                    parse_auth_registry_entry(path, now, keep_content)
                })
                .await
                .map_err(|error| {
                    DomainError::task(
                        "auth_parse_task_failed",
                        format!("认证文件解析任务失败: {error}"),
                    )
                    .with_source(error)
                })?;
                Ok::<(usize, LocalAuthEntry), anyhow::Error>((index, entry))
            }),
    )
    .buffer_unordered(AUTH_REGISTRY_PARSE_CONCURRENCY)
    .collect::<Vec<_>>()
    .await
    .into_iter()
    .collect::<Result<Vec<_>>>()?;

    indexed.sort_by_key(|(index, _)| *index);
    Ok(indexed.into_iter().map(|(_, entry)| entry).collect())
}

pub(crate) fn apply_duplicate_marker(
    record: &mut AuthFileRecord,
    seen: &mut BTreeMap<String, String>,
) {
    let duplicate_key = duplicate_key(record);
    if duplicate_key.is_empty() || record.status == "invalid" || record.status == "duplicate" {
        return;
    }
    if let Some(first_source) = seen.get(&duplicate_key) {
        record.status = "duplicate".into();
        record.status_message = duplicate_status_message(&duplicate_key, first_source);
        record.unavailable = true;
    } else {
        seen.insert(duplicate_key, record.path.clone());
    }
}

pub(crate) fn load_group_for_record(record: &AuthFileRecord) -> (String, String) {
    match record.status.as_str() {
        "ready" => ("pending".into(), "认证文件已加载，等待巡检".into()),
        "disabled" => ("disabled".into(), "认证文件已禁用，默认跳过巡检".into()),
        "expired" => ("expired".into(), "认证元数据已过期，需要重新登录".into()),
        "duplicate" => ("duplicate".into(), "重复账号，默认跳过巡检".into()),
        "invalid" => ("invalid".into(), record.status_message.clone()),
        _ => ("invalid".into(), record.status_message.clone()),
    }
}

use super::take_or_prepare_sub2api;
use crate::auth::clean_codex_plan_type;
use crate::conversion_plan::{
    ensure_no_output_conflicts, normalized_reverse_batch_size,
    reverse_output_candidates_for_prepared, reverse_output_path, reverse_progress_counts,
};
use crate::events::{emit_task_progress, task_id_or_default, REVERSE_PROGRESS_EVENT};
use crate::prepared::{PreparedTask, PreparedTaskManager};
use crate::tasks::ensure_task_active;
use crate::token_utils::str_field;
use crate::transaction::WriteTransaction;
use crate::{
    DomainError, NamedJsonContent, ReverseRequest, ReverseSummary, TaskCancellation,
    TaskProgressEvent, MAX_IN_MEMORY_REVERSE_FILES,
};
use anyhow::Result;
use chrono::Utc;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::AppHandle;

#[cfg(test)]
pub(crate) fn inner_sub2api_to_cpa(request: ReverseRequest) -> Result<ReverseSummary> {
    inner_sub2api_to_cpa_with_cancellation(request, None, None, None)
}

pub(crate) fn inner_sub2api_to_cpa_with_cancellation(
    request: ReverseRequest,
    app: Option<&AppHandle>,
    cancellation: Option<&TaskCancellation>,
    prepared_tasks: Option<&PreparedTaskManager>,
) -> Result<ReverseSummary> {
    ensure_task_active(cancellation)?;
    let task_id = task_id_or_default(&request.task_id, "reverse");
    let prepared = take_or_prepare_sub2api(
        request.prepared_task_id.as_deref(),
        request.input_path.as_deref(),
        request.json_content.as_deref(),
        &task_id,
        app,
        cancellation,
        prepared_tasks,
        REVERSE_PROGRESS_EVENT,
    )?;
    let result = run_reverse_output(&request, &prepared, &task_id, app, cancellation);
    prepared.cleanup();
    result
}

fn run_reverse_output(
    request: &ReverseRequest,
    prepared: &PreparedTask,
    task_id: &str,
    app: Option<&AppHandle>,
    cancellation: Option<&TaskCancellation>,
) -> Result<ReverseSummary> {
    let batch_size = normalized_reverse_batch_size(request.batch_size);
    let total = prepared.accounts;
    let mut files = Vec::new();
    let mut written = 0usize;
    let mut skipped = 0usize;
    let mut generated = 0usize;
    let mut processed = 0usize;
    let mut batch_directories = BTreeSet::new();
    let mut transaction = WriteTransaction::new(task_id);
    let output_dir = request
        .output_dir
        .as_ref()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from);

    if output_dir.is_none() && total > MAX_IN_MEMORY_REVERSE_FILES {
        return Err(DomainError::validation(
            "reverse_memory_limit_exceeded",
            format!(
                "检测到 {total} 个账号；为避免大量认证 JSON 通过前端内存回传，请先选择输出目录（内存模式最多支持 {MAX_IN_MEMORY_REVERSE_FILES} 个账号）"
            ),
        )
        .into());
    }

    if let Some(dir) = &output_dir {
        ensure_no_output_conflicts(
            "sub2api_to_cpa",
            reverse_output_candidates_for_prepared(
                prepared,
                Some(dir.to_string_lossy().as_ref()),
                batch_size,
            )?,
            request.overwrite_existing,
        )?;
        fs::create_dir_all(dir)?;
    }

    emit_task_progress(
        app,
        REVERSE_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id: task_id.into(),
            phase: "writing".into(),
            processed,
            total,
            counts: reverse_progress_counts(0, 0, 0, 0),
            message: format!("准备反导出 {total} 个账号"),
            performance: None,
        },
    );

    let mut last_progress_emit = Instant::now();
    prepared.for_each_account(|_, account| {
        ensure_task_active(cancellation)?;
        let credentials = account.get("credentials").unwrap_or(&Value::Null);
        let email = str_field(credentials, "email")
            .or_else(|| str_field(&account, "name"))
            .unwrap_or_default();
        if email.is_empty() {
            skipped += 1;
            processed += 1;
            if last_progress_emit.elapsed() >= Duration::from_millis(100) {
                let batches = batch_size.map_or(0, |size| generated.div_ceil(size));
                emit_task_progress(
                    app,
                    REVERSE_PROGRESS_EVENT,
                    TaskProgressEvent {
                        task_id: task_id.into(),
                        phase: "writing".into(),
                        processed,
                        total,
                        counts: reverse_progress_counts(generated, written, skipped, batches),
                        message: format!("已处理 {processed}/{total} 个账号"),
                        performance: None,
                    },
                );
                last_progress_emit = Instant::now();
            }
            return Ok(());
        }
        let mut token = Map::new();
        token.insert("type".into(), json!("codex"));
        if let Some(plan_type) = clean_codex_plan_type(str_field(credentials, "plan_type"))
            .or_else(|| clean_codex_plan_type(str_field(credentials, "planType")))
        {
            token.insert("plan_type".into(), json!(plan_type));
        }
        token.insert("email".into(), json!(email.clone()));
        token.insert("token_source".into(), json!("sub2api_export"));
        token.insert(
            "refresh_token".into(),
            json!(str_field(credentials, "refresh_token").unwrap_or_default()),
        );
        token.insert(
            "access_token".into(),
            json!(str_field(credentials, "access_token").unwrap_or_default()),
        );
        token.insert(
            "id_token".into(),
            json!(str_field(credentials, "id_token").unwrap_or_default()),
        );
        token.insert("saved_at".into(), json!(Utc::now().to_rfc3339()));
        if let Some(account_id) =
            str_field(credentials, "chatgpt_account_id").filter(|value| !value.is_empty())
        {
            token.insert("account_id".into(), json!(account_id));
        }
        if let Some(expires_at) =
            str_field(credentials, "expires_at").filter(|value| !value.is_empty())
        {
            token.insert("expired".into(), json!(expires_at));
        }
        if let Some(scope) = str_field(credentials, "scope").filter(|value| !value.is_empty()) {
            token.insert("scope".into(), json!(scope));
        }
        if let Some(token_type) =
            str_field(credentials, "token_type").filter(|value| !value.is_empty())
        {
            token.insert("token_type".into(), json!(token_type));
        }
        let relative_path = reverse_output_path(Path::new(""), &email, generated, batch_size);
        let name = relative_path.display().to_string();
        let token_text = serde_json::to_string_pretty(&Value::Object(token))?;
        if let Some(dir) = &output_dir {
            let path = dir.join(&relative_path);
            transaction.stage_bytes(&path, token_text.as_bytes())?;
            if batch_size.is_some() {
                if let Some(parent) = path.parent() {
                    batch_directories.insert(parent.display().to_string());
                }
            }
            written += 1;
        } else {
            files.push(NamedJsonContent {
                name,
                content: token_text,
            });
        }
        generated += 1;
        processed += 1;

        if last_progress_emit.elapsed() >= Duration::from_millis(100) || processed == total {
            let batches = batch_size.map_or(0, |size| generated.div_ceil(size));
            emit_task_progress(
                app,
                REVERSE_PROGRESS_EVENT,
                TaskProgressEvent {
                    task_id: task_id.into(),
                    phase: "writing".into(),
                    processed,
                    total,
                    counts: reverse_progress_counts(generated, written, skipped, batches),
                    message: match batch_size {
                        Some(size) if generated > 0 => format!(
                            "正在写入 batch-{:03}，已生成 {generated} 个认证文件",
                            (generated - 1) / size + 1
                        ),
                        _ => format!("已生成 {generated} 个认证文件"),
                    },
                    performance: None,
                },
            );
            last_progress_emit = Instant::now();
        }
        Ok(())
    })?;

    ensure_task_active(cancellation)?;
    transaction.commit()?;

    let batches = batch_size.map_or(0, |size| generated.div_ceil(size));
    emit_task_progress(
        app,
        REVERSE_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id: task_id.into(),
            phase: "completed".into(),
            processed,
            total,
            counts: reverse_progress_counts(generated, written, skipped, batches),
            message: match batch_size {
                Some(_) => format!("反导出完成：生成 {generated} 个认证文件，共 {batches} 个批次"),
                None => format!("反导出完成：生成 {generated} 个认证文件"),
            },
            performance: None,
        },
    );

    Ok(ReverseSummary {
        accounts: total,
        written,
        skipped,
        output_dir: output_dir.map(|path| path.display().to_string()),
        files,
        batch_size,
        batches,
        batch_directories: batch_directories.into_iter().collect(),
    })
}

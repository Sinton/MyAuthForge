use crate::conversion_plan::{
    build_convert_accounts, convert_output_candidates_for_count, ensure_no_output_conflicts,
    normalized_reverse_batch_size, reverse_output_candidates_for_accounts, reverse_output_path,
    reverse_progress_counts, split_output_candidates, ConvertAccounts,
};
use crate::events::{emit_task_progress, task_id_or_default, REVERSE_PROGRESS_EVENT};
use crate::filesystem::{ensure_parent_dir, read_input_json};
use crate::token_utils::{clean_codex_plan_type, str_field};
use crate::{
    ConvertRequest, ConvertSummary, NamedJsonContent, PreviewSub2apiRequest, ReverseRequest,
    ReverseSummary, SplitRequest, SplitSummary, Sub2apiPreviewSummary, TaskProgressEvent,
    DEFAULT_CHUNK_SIZE, MAX_CHUNK_SIZE, MAX_IN_MEMORY_CONVERT_ACCOUNTS,
    MAX_IN_MEMORY_REVERSE_FILES,
};
use anyhow::{anyhow, Result};
use chrono::Utc;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::AppHandle;

struct SplitResult {
    part_files: Vec<String>,
    part_texts: Vec<NamedJsonContent>,
}

pub(crate) fn effective_chunk_size(chunk_size: Option<usize>) -> usize {
    chunk_size
        .filter(|size| *size > 0)
        .unwrap_or(DEFAULT_CHUNK_SIZE)
        .min(MAX_CHUNK_SIZE)
}

fn split_output(
    data: &Value,
    chunk_size: usize,
    output_prefix: Option<PathBuf>,
) -> Result<SplitResult> {
    let accounts = data
        .get("accounts")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("sub2api JSON 缺少 accounts 数组"))?;
    let proxies = data.get("proxies").cloned().unwrap_or_else(|| json!([]));
    let mut part_files = Vec::new();
    let mut part_texts = Vec::new();
    for (index, chunk) in accounts.chunks(chunk_size).enumerate() {
        let part_no = index + 1;
        let output = json!({
            "exported_at": Utc::now().to_rfc3339(),
            "proxies": proxies,
            "accounts": chunk,
        });
        let text = serde_json::to_string_pretty(&output)?;
        if let Some(prefix) = &output_prefix {
            let path = PathBuf::from(format!("{}-part{:02}.json", prefix.display(), part_no));
            ensure_parent_dir(&path)?;
            fs::write(&path, &text)?;
            part_files.push(path.display().to_string());
        } else {
            part_texts.push(NamedJsonContent {
                name: format!("part{part_no:02}.json"),
                content: text,
            });
        }
    }
    Ok(SplitResult {
        part_files,
        part_texts,
    })
}

pub(crate) fn inner_convert_to_sub2api(request: ConvertRequest) -> Result<ConvertSummary> {
    let now = Utc::now();
    let prepared = build_convert_accounts(&request, now)?;
    let accounts_len = prepared.accounts.len();
    ensure_no_output_conflicts(
        "convert_to_sub2api",
        convert_output_candidates_for_count(&request, accounts_len)?,
        request.overwrite_existing,
    )?;
    let split_requested = request.chunk_size.is_some();
    let writes_main_file = !split_requested
        && request
            .output_path
            .as_ref()
            .is_some_and(|path| !path.trim().is_empty());
    if !split_requested && !writes_main_file && accounts_len > MAX_IN_MEMORY_CONVERT_ACCOUNTS {
        return Err(anyhow!(
            "检测到 {accounts_len} 个账号；页面 JSON 最多支持 {MAX_IN_MEMORY_CONVERT_ACCOUNTS} 个账号，请改用单个文件或分片文件输出"
        ));
    }
    let ConvertAccounts {
        source_files_len,
        accounts,
        duplicates_skipped,
        skipped_invalid,
        issues,
    } = prepared;

    let output = json!({
        "exported_at": now.to_rfc3339(),
        "proxies": [],
        "accounts": accounts,
    });
    let mut output_path = None;
    let mut json_text = None;
    let mut part_files = Vec::new();
    let mut part_texts = Vec::new();

    if split_requested {
        let effective_chunk_size = effective_chunk_size(request.chunk_size);
        let prefix = request
            .output_prefix
            .as_ref()
            .filter(|value| !value.trim().is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                output_path
                    .as_ref()
                    .map(|path| PathBuf::from(path).with_extension(""))
            })
            .ok_or_else(|| anyhow!("分片输出需要选择输出文件位置"))?;
        let split = split_output(&output, effective_chunk_size, Some(prefix))?;
        part_files = split.part_files;
        part_texts = split.part_texts;
    } else {
        let text = serde_json::to_string_pretty(&output)?;
        if let Some(path) = request
            .output_path
            .as_ref()
            .filter(|path| !path.trim().is_empty())
        {
            let path = PathBuf::from(path);
            ensure_parent_dir(&path)?;
            fs::write(&path, &text)?;
            output_path = Some(path.display().to_string());
        } else {
            json_text = Some(text);
        }
    }

    Ok(ConvertSummary {
        input_files: source_files_len,
        input_contents: request.json_contents.len(),
        accounts: accounts_len,
        duplicates_skipped,
        skipped_invalid,
        issues,
        output_path,
        json_text,
        part_files,
        part_texts,
    })
}

#[cfg(test)]
pub(crate) fn inner_sub2api_to_cpa(request: ReverseRequest) -> Result<ReverseSummary> {
    inner_sub2api_to_cpa_with_progress(request, None)
}

pub(crate) fn inner_sub2api_to_cpa_with_progress(
    request: ReverseRequest,
    app: Option<&AppHandle>,
) -> Result<ReverseSummary> {
    let task_id = task_id_or_default(&request.task_id, "reverse");
    let batch_size = normalized_reverse_batch_size(request.batch_size);
    let content = read_input_json(
        request.input_path.as_deref(),
        request.json_content.as_deref(),
    )?;
    let data: Value = serde_json::from_str(&content)?;
    let accounts = data
        .get("accounts")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("sub2api JSON 缺少 accounts 数组"))?;
    let total = accounts.len();
    let mut files = Vec::new();
    let mut written = 0usize;
    let mut skipped = 0usize;
    let mut generated = 0usize;
    let mut processed = 0usize;
    let mut batch_directories = BTreeSet::new();
    let output_dir = request
        .output_dir
        .as_ref()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from);

    if output_dir.is_none() && total > MAX_IN_MEMORY_REVERSE_FILES {
        return Err(anyhow!(
            "检测到 {total} 个账号；为避免大量认证 JSON 通过前端内存回传，请先选择输出目录（内存模式最多支持 {MAX_IN_MEMORY_REVERSE_FILES} 个账号）"
        ));
    }

    if let Some(dir) = &output_dir {
        ensure_no_output_conflicts(
            "sub2api_to_cpa",
            reverse_output_candidates_for_accounts(accounts, dir, batch_size),
            request.overwrite_existing,
        )?;
        fs::create_dir_all(dir)?;
    }

    emit_task_progress(
        app,
        REVERSE_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id: task_id.clone(),
            phase: "writing".into(),
            processed,
            total,
            counts: reverse_progress_counts(0, 0, 0, 0),
            message: format!("准备反导出 {total} 个账号"),
        },
    );

    let mut last_progress_emit = Instant::now();
    for account in accounts {
        let credentials = account.get("credentials").unwrap_or(&Value::Null);
        let email = str_field(credentials, "email")
            .or_else(|| str_field(account, "name"))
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
                        task_id: task_id.clone(),
                        phase: "writing".into(),
                        processed,
                        total,
                        counts: reverse_progress_counts(generated, written, skipped, batches),
                        message: format!("已处理 {processed}/{total} 个账号"),
                    },
                );
                last_progress_emit = Instant::now();
            }
            continue;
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
            ensure_parent_dir(&path)?;
            fs::write(&path, &token_text)?;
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
                    task_id: task_id.clone(),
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
                },
            );
            last_progress_emit = Instant::now();
        }
    }

    let batches = batch_size.map_or(0, |size| generated.div_ceil(size));
    emit_task_progress(
        app,
        REVERSE_PROGRESS_EVENT,
        TaskProgressEvent {
            task_id,
            phase: "completed".into(),
            processed,
            total,
            counts: reverse_progress_counts(generated, written, skipped, batches),
            message: match batch_size {
                Some(_) => format!("反导出完成：生成 {generated} 个认证文件，共 {batches} 个批次"),
                None => format!("反导出完成：生成 {generated} 个认证文件"),
            },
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

pub(crate) fn inner_split_sub2api(request: SplitRequest) -> Result<SplitSummary> {
    if request.chunk_size == 0 {
        return Err(anyhow!("分片大小必须大于 0"));
    }
    ensure_no_output_conflicts(
        "split_sub2api",
        split_output_candidates(&request)?,
        request.overwrite_existing,
    )?;
    let chunk_size = effective_chunk_size(Some(request.chunk_size));
    let content = read_input_json(
        request.input_path.as_deref(),
        request.json_content.as_deref(),
    )?;
    let data: Value = serde_json::from_str(&content)?;
    let accounts = data
        .get("accounts")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("sub2api JSON 缺少 accounts 数组"))?;
    let split = split_output(
        &data,
        chunk_size,
        request
            .output_prefix
            .as_ref()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from),
    )?;
    Ok(SplitSummary {
        accounts: accounts.len(),
        chunk_size,
        part_files: split.part_files,
        part_texts: split.part_texts,
    })
}

pub(crate) fn inner_preview_sub2api(request: PreviewSub2apiRequest) -> Sub2apiPreviewSummary {
    let mut issues = Vec::new();
    let source = if request
        .json_content
        .as_deref()
        .is_some_and(|value| !value.trim().is_empty())
    {
        "inline".to_string()
    } else if request
        .input_path
        .as_deref()
        .is_some_and(|value| !value.trim().is_empty())
    {
        "file".to_string()
    } else {
        "none".to_string()
    };
    let chunk_size = effective_chunk_size(Some(request.chunk_size));
    if request.chunk_size == 0 {
        issues.push("每片账号数必须大于 0".to_string());
    }
    if request.chunk_size > MAX_CHUNK_SIZE {
        issues.push(format!(
            "每片账号数最大为 {MAX_CHUNK_SIZE}，执行时会按 {MAX_CHUNK_SIZE} 处理"
        ));
    }

    let mut accounts = 0usize;
    if source == "none" {
        issues.push("需要提供 Sub2API 文件或 JSON 内容".to_string());
    } else {
        match read_input_json(
            request.input_path.as_deref(),
            request.json_content.as_deref(),
        ) {
            Ok(content) => match serde_json::from_str::<Value>(&content) {
                Ok(data) => match data.get("accounts").and_then(Value::as_array) {
                    Some(items) => {
                        accounts = items.len();
                        if accounts == 0 {
                            issues.push("accounts 数组为空，执行后不会生成分片文件".to_string());
                        }
                    }
                    None => issues.push("sub2api JSON 缺少 accounts 数组".to_string()),
                },
                Err(error) => issues.push(format!("JSON 解析失败: {error}")),
            },
            Err(error) => issues.push(format!("读取失败: {error:#}")),
        }
    }

    let estimated_parts = if accounts == 0 {
        0
    } else {
        (accounts + chunk_size - 1) / chunk_size
    };

    Sub2apiPreviewSummary {
        accounts,
        chunk_size,
        estimated_parts,
        source,
        output_prefix: request
            .output_prefix
            .filter(|value| !value.trim().is_empty()),
        issues,
    }
}

use crate::auth::{parse_source_files_for_sub2api, parse_token_json_for_sub2api};
use crate::conversion::effective_chunk_size;
use crate::filesystem::{collect_json_files, read_input_json, safe_file_name};
use crate::token_utils::str_field;
use crate::{
    ConvertRequest, OutputConflictItem, OutputConflictRequest, OutputConflictSummary,
    ReverseRequest, SplitRequest, MAX_REVERSE_BATCH_SIZE,
};
use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub(crate) struct ConvertAccounts {
    pub(crate) source_files_len: usize,
    pub(crate) accounts: Vec<Value>,
    pub(crate) duplicates_skipped: usize,
    pub(crate) skipped_invalid: usize,
    pub(crate) issues: Vec<String>,
}

#[derive(Clone)]
pub(crate) struct OutputPathCandidate {
    pub(crate) path: PathBuf,
    pub(crate) source: String,
}

pub(crate) fn build_convert_accounts(
    request: &ConvertRequest,
    now: DateTime<Utc>,
) -> Result<ConvertAccounts> {
    let source_files = collect_json_files(&request.input_paths, request.recursive)?;
    let mut accounts = Vec::new();
    let mut seen = HashSet::new();
    let mut duplicates_skipped = 0usize;
    let mut skipped_invalid = 0usize;
    let mut issues = Vec::new();

    for (index, parsed) in parse_source_files_for_sub2api(&source_files, now) {
        match parsed {
            Ok(parsed) => {
                let key = parsed.email.to_ascii_lowercase();
                if !seen.insert(key) {
                    duplicates_skipped += 1;
                    continue;
                }
                accounts.push(parsed.account);
            }
            Err(message) => {
                skipped_invalid += 1;
                let source = source_files
                    .get(index)
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| format!("file#{index}"));
                issues.push(format!("{source}: {message}"));
            }
        }
    }

    for item in &request.json_contents {
        match parse_token_json_for_sub2api(&item.content, &item.name, now) {
            Ok(parsed) => {
                let key = parsed.email.to_ascii_lowercase();
                if !seen.insert(key) {
                    duplicates_skipped += 1;
                    continue;
                }
                accounts.push(parsed.account);
            }
            Err(error) => {
                skipped_invalid += 1;
                issues.push(format!("{}: {error}", item.name));
            }
        }
    }

    Ok(ConvertAccounts {
        source_files_len: source_files.len(),
        accounts,
        duplicates_skipped,
        skipped_invalid,
        issues,
    })
}

pub(crate) fn inner_check_output_conflicts(
    request: &OutputConflictRequest,
) -> Result<OutputConflictSummary> {
    match request.task.as_str() {
        "convert_to_sub2api" | "convert" => {
            let request = request
                .convert
                .as_ref()
                .ok_or_else(|| anyhow!("缺少 convert 覆盖预检参数"))?;
            let prepared = build_convert_accounts(request, Utc::now())?;
            let accounts = prepared.accounts.len();
            let mut summary = detect_output_conflicts(
                "convert_to_sub2api",
                convert_output_candidates_for_count(request, accounts)?,
            )?;
            summary.accounts = Some(accounts);
            summary.source_files = Some(prepared.source_files_len);
            summary.source_contents = Some(request.json_contents.len());
            summary.duplicates_skipped = Some(prepared.duplicates_skipped);
            summary.skipped_invalid = Some(prepared.skipped_invalid);
            summary.estimated_parts = request
                .chunk_size
                .map(|size| effective_chunk_size(Some(size)))
                .map(|size| accounts.div_ceil(size));
            Ok(summary)
        }
        "sub2api_to_cpa" | "reverse" => {
            let request = request
                .reverse
                .as_ref()
                .ok_or_else(|| anyhow!("缺少 reverse 覆盖预检参数"))?;
            let (candidates, accounts, skipped_invalid) = reverse_output_plan(request)?;
            let mut summary = detect_output_conflicts("sub2api_to_cpa", candidates)?;
            summary.accounts = Some(accounts);
            summary.source_files = Some(usize::from(request.input_path.is_some()));
            summary.source_contents = Some(usize::from(request.json_content.is_some()));
            summary.duplicates_skipped = Some(0);
            summary.skipped_invalid = Some(skipped_invalid);
            summary.estimated_parts = normalized_reverse_batch_size(request.batch_size)
                .map(|size| accounts.div_ceil(size));
            Ok(summary)
        }
        "split_sub2api" | "split" => detect_output_conflicts(
            "split_sub2api",
            split_output_candidates(
                request
                    .split
                    .as_ref()
                    .ok_or_else(|| anyhow!("缺少 split 覆盖预检参数"))?,
            )?,
        ),
        other => Err(anyhow!("未知覆盖预检任务: {other}")),
    }
}

pub(crate) fn ensure_no_output_conflicts(
    task: &str,
    candidates: Vec<OutputPathCandidate>,
    overwrite_existing: Option<bool>,
) -> Result<()> {
    if overwrite_existing.unwrap_or(false) {
        return Ok(());
    }
    let summary = detect_output_conflicts(task, candidates)?;
    if summary.conflicts.is_empty() {
        return Ok(());
    }
    let examples = summary
        .conflicts
        .iter()
        .take(3)
        .map(|item| item.path.as_str())
        .collect::<Vec<_>>()
        .join("；");
    Err(anyhow!(
        "输出路径存在冲突，请确认覆盖后重试：{}{}",
        examples,
        if summary.conflicts.len() > 3 {
            "；..."
        } else {
            ""
        }
    ))
}

pub(crate) fn detect_output_conflicts(
    task: &str,
    candidates: Vec<OutputPathCandidate>,
) -> Result<OutputConflictSummary> {
    let mut seen = BTreeSet::new();
    let mut conflicts = Vec::new();
    let checked_paths = candidates.len();

    for candidate in candidates {
        let key = normalize_output_key(&candidate.path)?;
        let exists = candidate.path.exists();
        let duplicate_in_batch = !seen.insert(key);
        if exists || duplicate_in_batch {
            let message = match (exists, duplicate_in_batch) {
                (true, true) => "文件已存在，且本次任务会重复写入同一路径",
                (true, false) => "文件已存在，继续执行会覆盖",
                (false, true) => "本次任务会重复写入同一路径",
                (false, false) => "",
            };
            conflicts.push(OutputConflictItem {
                path: candidate.path.display().to_string(),
                source: candidate.source,
                exists,
                duplicate_in_batch,
                message: message.to_string(),
            });
        }
    }

    Ok(OutputConflictSummary {
        task: task.to_string(),
        checked_paths,
        conflicts,
        accounts: None,
        estimated_parts: None,
        source_files: None,
        source_contents: None,
        duplicates_skipped: None,
        skipped_invalid: None,
    })
}

pub(crate) fn normalize_output_key(path: &Path) -> Result<String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    Ok(absolute
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase())
}

pub(crate) fn candidate(path: PathBuf, source: &str) -> OutputPathCandidate {
    OutputPathCandidate {
        path,
        source: source.to_string(),
    }
}

pub(crate) fn convert_output_candidates_for_count(
    request: &ConvertRequest,
    accounts_len: usize,
) -> Result<Vec<OutputPathCandidate>> {
    let mut candidates = Vec::new();
    let main_output = request
        .output_path
        .as_ref()
        .filter(|path| !path.trim().is_empty())
        .map(PathBuf::from);
    let split_requested = request.chunk_size.is_some();

    if !split_requested {
        if let Some(path) = &main_output {
            candidates.push(candidate(path.clone(), "Sub2API 主输出文件"));
        }
        return Ok(candidates);
    }

    let prefix = request
        .output_prefix
        .as_ref()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| main_output.as_ref().map(|path| path.with_extension("")))
        .ok_or_else(|| anyhow!("分片输出需要选择输出文件位置"))?;
    if accounts_len > 0 {
        let effective_chunk_size = effective_chunk_size(request.chunk_size);
        candidates.extend(split_output_path_candidates(
            prefix,
            accounts_len,
            effective_chunk_size,
            "Sub2API 分片文件",
        ));
    }

    Ok(candidates)
}

pub(crate) fn reverse_output_plan(
    request: &ReverseRequest,
) -> Result<(Vec<OutputPathCandidate>, usize, usize)> {
    let content = read_input_json(
        request.input_path.as_deref(),
        request.json_content.as_deref(),
    )?;
    let data: Value = serde_json::from_str(&content)?;
    let accounts = data
        .get("accounts")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("sub2api JSON 缺少 accounts 数组"))?;
    let skipped_invalid = accounts
        .iter()
        .filter(|account| {
            let credentials = account.get("credentials").unwrap_or(&Value::Null);
            str_field(credentials, "email")
                .or_else(|| str_field(account, "name"))
                .is_none_or(|email| email.is_empty())
        })
        .count();
    let Some(output_dir) = request
        .output_dir
        .as_ref()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
    else {
        return Ok((Vec::new(), accounts.len(), skipped_invalid));
    };
    Ok((
        reverse_output_candidates_for_accounts(
            accounts,
            &output_dir,
            normalized_reverse_batch_size(request.batch_size),
        ),
        accounts.len(),
        skipped_invalid,
    ))
}

pub(crate) fn reverse_output_candidates_for_accounts(
    accounts: &[Value],
    output_dir: &Path,
    batch_size: Option<usize>,
) -> Vec<OutputPathCandidate> {
    let mut candidates = Vec::new();
    let mut export_index = 0usize;
    for account in accounts {
        let credentials = account.get("credentials").unwrap_or(&Value::Null);
        let email = str_field(credentials, "email")
            .or_else(|| str_field(account, "name"))
            .unwrap_or_default();
        if email.is_empty() {
            continue;
        }
        candidates.push(candidate(
            reverse_output_path(output_dir, &email, export_index, batch_size),
            "CPA/Token 反导出文件",
        ));
        export_index += 1;
    }
    candidates
}

pub(crate) fn normalized_reverse_batch_size(batch_size: Option<usize>) -> Option<usize> {
    batch_size.map(|size| size.clamp(1, MAX_REVERSE_BATCH_SIZE))
}

pub(crate) fn reverse_output_path(
    output_dir: &Path,
    email: &str,
    export_index: usize,
    batch_size: Option<usize>,
) -> PathBuf {
    let file_name = format!("{}.json", safe_file_name(email));
    match batch_size {
        Some(size) => output_dir
            .join(format!("batch-{:03}", export_index / size + 1))
            .join(file_name),
        None => output_dir.join(file_name),
    }
}

pub(crate) fn reverse_progress_counts(
    generated: usize,
    written: usize,
    skipped: usize,
    batches: usize,
) -> BTreeMap<String, usize> {
    BTreeMap::from([
        ("generated".into(), generated),
        ("written".into(), written),
        ("skipped".into(), skipped),
        ("batches".into(), batches),
    ])
}

pub(crate) fn split_output_candidates(request: &SplitRequest) -> Result<Vec<OutputPathCandidate>> {
    if request.chunk_size == 0 {
        return Err(anyhow!("分片大小必须大于 0"));
    }
    let Some(prefix) = request
        .output_prefix
        .as_ref()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
    else {
        return Ok(Vec::new());
    };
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

    Ok(split_output_path_candidates(
        prefix,
        accounts.len(),
        chunk_size,
        "Sub2API 分片文件",
    ))
}

pub(crate) fn split_output_path_candidates(
    prefix: PathBuf,
    accounts_len: usize,
    chunk_size: usize,
    source: &str,
) -> Vec<OutputPathCandidate> {
    if accounts_len == 0 || chunk_size == 0 {
        return Vec::new();
    }
    let part_count = (accounts_len + chunk_size - 1) / chunk_size;
    (1..=part_count)
        .map(|part_no| {
            candidate(
                PathBuf::from(format!("{}-part{:02}.json", prefix.display(), part_no)),
                source,
            )
        })
        .collect()
}

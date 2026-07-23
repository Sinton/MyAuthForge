use anyhow::{anyhow, Context, Result};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Duration as ChronoDuration, TimeZone, Utc};
use futures::stream::{self, StreamExt};
use reqwest::{Client, Proxy};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use walkdir::WalkDir;

const CODEX_USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
const CODEX_TOKEN_URL: &str = "https://auth.openai.com/oauth/token";
const CODEX_CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
const AUTH_CLAIM_KEY: &str = "https://api.openai.com/auth";
const DEFAULT_CHUNK_SIZE: usize = 300;
const MAX_CHUNK_SIZE: usize = 300;
const ACCESS_TOKEN_REFRESH_LEEWAY_SECS: i64 = 60;
const DEFAULT_AUTH_REGISTRY_BATCH_SIZE: usize = 50;
const MAX_AUTH_REGISTRY_BATCH_SIZE: usize = 500;
const AUTH_REGISTRY_PARSE_CONCURRENCY: usize = 8;
const DEFAULT_INSPECT_RESULT_BATCH_SIZE: usize = 1;
const MAX_INSPECT_RESULT_BATCH_SIZE: usize = 100;
const MAX_REVERSE_BATCH_SIZE: usize = 5000;
const MAX_IN_MEMORY_CONVERT_ACCOUNTS: usize = 1000;
const MAX_IN_MEMORY_REVERSE_FILES: usize = 1000;
const AUTH_REGISTRY_PROGRESS_EVENT: &str = "auth-registry-progress";
const INSPECT_PROGRESS_EVENT: &str = "inspect-progress";
const INSPECT_RESULT_BATCH_EVENT: &str = "inspect-result-batch";
const REVERSE_PROGRESS_EVENT: &str = "reverse-progress";

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct NamedJsonContent {
    pub name: String,
    pub content: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AuthRegistryRequest {
    pub input_path: String,
    pub recursive: bool,
    pub task_id: Option<String>,
    pub batch_size: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ConvertRequest {
    pub input_paths: Vec<String>,
    pub json_contents: Vec<NamedJsonContent>,
    pub recursive: bool,
    pub output_path: Option<String>,
    pub chunk_size: Option<usize>,
    pub output_prefix: Option<String>,
    pub overwrite_existing: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ConvertSummary {
    pub input_files: usize,
    pub input_contents: usize,
    pub accounts: usize,
    pub duplicates_skipped: usize,
    pub skipped_invalid: usize,
    pub issues: Vec<String>,
    pub output_path: Option<String>,
    pub json_text: Option<String>,
    pub part_files: Vec<String>,
    pub part_texts: Vec<NamedJsonContent>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReverseRequest {
    pub input_path: Option<String>,
    pub json_content: Option<String>,
    pub output_dir: Option<String>,
    pub batch_size: Option<usize>,
    pub task_id: Option<String>,
    pub overwrite_existing: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReverseSummary {
    pub accounts: usize,
    pub written: usize,
    pub skipped: usize,
    pub output_dir: Option<String>,
    pub files: Vec<NamedJsonContent>,
    pub batch_size: Option<usize>,
    pub batches: usize,
    pub batch_directories: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SplitRequest {
    pub input_path: Option<String>,
    pub json_content: Option<String>,
    pub chunk_size: usize,
    pub output_prefix: Option<String>,
    pub overwrite_existing: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SplitSummary {
    pub accounts: usize,
    pub chunk_size: usize,
    pub part_files: Vec<String>,
    pub part_texts: Vec<NamedJsonContent>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PreviewSub2apiRequest {
    pub input_path: Option<String>,
    pub json_content: Option<String>,
    pub chunk_size: usize,
    pub output_prefix: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Sub2apiPreviewSummary {
    pub accounts: usize,
    pub chunk_size: usize,
    pub estimated_parts: usize,
    pub source: String,
    pub output_prefix: Option<String>,
    pub issues: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OutputConflictRequest {
    pub task: String,
    pub convert: Option<ConvertRequest>,
    pub reverse: Option<ReverseRequest>,
    pub split: Option<SplitRequest>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OutputConflictItem {
    pub path: String,
    pub source: String,
    pub exists: bool,
    pub duplicate_in_batch: bool,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OutputConflictSummary {
    pub task: String,
    pub checked_paths: usize,
    pub conflicts: Vec<OutputConflictItem>,
    pub accounts: Option<usize>,
    pub estimated_parts: Option<usize>,
    pub source_files: Option<usize>,
    pub source_contents: Option<usize>,
    pub duplicates_skipped: Option<usize>,
    pub skipped_invalid: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct InspectRequest {
    pub input_paths: Vec<String>,
    pub json_contents: Vec<NamedJsonContent>,
    pub recursive: bool,
    pub proxy: Option<String>,
    pub timeout_secs: Option<u64>,
    pub concurrency: Option<usize>,
    pub threshold_percent: Option<f64>,
    pub task_id: Option<String>,
    pub batch_size: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct InspectResult {
    pub auth_index: String,
    pub name: String,
    pub provider: String,
    pub email: String,
    pub account_id: String,
    pub source: String,
    pub path: String,
    pub size: u64,
    pub modtime: String,
    pub status: String,
    pub status_message: String,
    pub disabled: bool,
    pub unavailable: bool,
    pub account_type: Option<String>,
    pub plan_type: Option<String>,
    pub account: Option<String>,
    pub last_refresh: Option<String>,
    pub expires_at: Option<String>,
    pub group: String,
    pub used_percent: Option<f64>,
    pub primary_used_percent: Option<f64>,
    pub primary_reset_at: Option<String>,
    pub secondary_used_percent: Option<f64>,
    pub secondary_reset_at: Option<String>,
    pub reason: String,
    pub status_code: Option<u16>,
    pub refresh_status: Option<String>,
    pub refresh_message: Option<String>,
    pub error_type: Option<String>,
    pub error_code: Option<String>,
    pub diagnostic_message: Option<String>,
    pub raw_response: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct InspectSummary {
    pub total: usize,
    pub results: Vec<InspectResult>,
    pub counts: BTreeMap<String, usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TaskProgressEvent {
    pub task_id: String,
    pub phase: String,
    pub processed: usize,
    pub total: usize,
    pub counts: BTreeMap<String, usize>,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct InspectResultBatchEvent {
    pub task_id: String,
    pub processed: usize,
    pub total: usize,
    pub counts: BTreeMap<String, usize>,
    pub results: Vec<InspectResult>,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TrashMoveRequest {
    pub paths: Vec<String>,
    pub trash_dir: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TrashMoveItem {
    pub source: String,
    pub destination: Option<String>,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TrashMoveSummary {
    pub requested: usize,
    pub moved: usize,
    pub skipped: usize,
    pub trash_dir: String,
    pub results: Vec<TrashMoveItem>,
}

#[derive(Debug, Clone)]
struct ParsedToken {
    account: Value,
    email: String,
    access_token: String,
    refresh_token: String,
    id_token: String,
    token_type: String,
    expires_at: Option<DateTime<Utc>>,
    account_id: String,
    auth_file: AuthFileRecord,
}

#[derive(Debug, Clone)]
struct RefreshedCodexToken {
    access_token: String,
    refresh_token: String,
    id_token: String,
    token_type: String,
    account_id: String,
    email: String,
    expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
struct UsageProbeResponse {
    status_code: u16,
    body_text: String,
    body_json: Value,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AuthFileRecord {
    pub auth_index: String,
    pub name: String,
    pub provider: String,
    pub email: String,
    pub account_id: String,
    pub status: String,
    pub status_message: String,
    pub disabled: bool,
    pub unavailable: bool,
    pub source: String,
    pub path: String,
    pub size: u64,
    pub modtime: String,
    pub account_type: Option<String>,
    pub plan_type: Option<String>,
    pub account: Option<String>,
    pub last_refresh: Option<String>,
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone)]
struct LocalAuthEntry {
    record: AuthFileRecord,
    content: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct UsageWindows {
    primary_used_percent: Option<f64>,
    primary_reset_at: Option<String>,
    secondary_used_percent: Option<f64>,
    secondary_reset_at: Option<String>,
    plan_type: Option<String>,
}

#[derive(Debug, Clone)]
struct CodexClassification {
    group: String,
    used_percent: Option<f64>,
    reason: String,
    usage: UsageWindows,
    diagnostic: DiagnosticInfo,
}

#[derive(Debug, Clone, Default)]
struct DiagnosticInfo {
    error_type: Option<String>,
    error_code: Option<String>,
    message: Option<String>,
    raw_response: Option<String>,
}

impl DiagnosticInfo {
    fn from_local_error(error_code: &str, message: &str) -> Self {
        Self {
            error_type: Some("local_error".into()),
            error_code: Some(error_code.into()),
            message: Some(short_error_detail(message)),
            raw_response: None,
        }
    }

    fn from_upstream(status_code: u16, body_json: &Value, body_text: &str) -> Self {
        let error = body_json.get("error").unwrap_or(&Value::Null);
        let detail = body_json.get("detail").unwrap_or(&Value::Null);
        let message = str_field(error, "message")
            .or_else(|| str_field(body_json, "message"))
            .or_else(|| str_field(detail, "message"));
        let error_type = str_field(error, "type")
            .or_else(|| str_field(body_json, "type"))
            .or_else(|| str_field(detail, "type"))
            .or_else(|| Some(format!("http_status_{status_code}")));
        let error_code = str_field(error, "code")
            .or_else(|| str_field(body_json, "code"))
            .or_else(|| str_field(detail, "code"))
            .or_else(|| infer_error_code(status_code, body_text));
        Self {
            error_type,
            error_code,
            message,
            raw_response: normalize_raw_response(body_json, body_text),
        }
    }
}

#[tauri::command]
async fn load_auth_directory(
    app: AppHandle,
    request: AuthRegistryRequest,
) -> std::result::Result<InspectSummary, String> {
    inner_load_auth_directory(request, Some(&app))
        .await
        .map_err(to_error)
}

#[tauri::command]
fn move_auth_files_to_trash(
    request: TrashMoveRequest,
) -> std::result::Result<TrashMoveSummary, String> {
    inner_move_auth_files_to_trash(request).map_err(to_error)
}

#[tauri::command]
fn convert_to_sub2api(request: ConvertRequest) -> std::result::Result<ConvertSummary, String> {
    inner_convert_to_sub2api(request).map_err(to_error)
}

#[tauri::command]
async fn check_output_conflicts(
    request: OutputConflictRequest,
) -> std::result::Result<OutputConflictSummary, String> {
    tokio::task::spawn_blocking(move || inner_check_output_conflicts(&request))
        .await
        .map_err(|error| format!("输出路径检查任务执行失败: {error}"))?
        .map_err(to_error)
}

#[tauri::command]
async fn sub2api_to_cpa(
    app: AppHandle,
    request: ReverseRequest,
) -> std::result::Result<ReverseSummary, String> {
    tokio::task::spawn_blocking(move || inner_sub2api_to_cpa_with_progress(request, Some(&app)))
        .await
        .map_err(|error| format!("CPA/Token 反导出任务执行失败: {error}"))?
        .map_err(to_error)
}

#[tauri::command]
fn split_sub2api(request: SplitRequest) -> std::result::Result<SplitSummary, String> {
    inner_split_sub2api(request).map_err(to_error)
}

#[tauri::command]
fn preview_sub2api(
    request: PreviewSub2apiRequest,
) -> std::result::Result<Sub2apiPreviewSummary, String> {
    Ok(inner_preview_sub2api(request))
}

#[tauri::command]
async fn inspect_codex_accounts(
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

fn task_id_or_default(task_id: &Option<String>, fallback: &str) -> String {
    task_id
        .as_ref()
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("{fallback}-{}", Utc::now().timestamp_millis()))
}

fn auth_registry_batch_size(batch_size: Option<usize>) -> usize {
    batch_size
        .unwrap_or(DEFAULT_AUTH_REGISTRY_BATCH_SIZE)
        .clamp(1, MAX_AUTH_REGISTRY_BATCH_SIZE)
}

fn inspect_result_batch_size(batch_size: Option<usize>) -> usize {
    batch_size
        .unwrap_or(DEFAULT_INSPECT_RESULT_BATCH_SIZE)
        .clamp(1, MAX_INSPECT_RESULT_BATCH_SIZE)
}

fn emit_task_progress(app: Option<&AppHandle>, event_name: &str, payload: TaskProgressEvent) {
    if let Some(app) = app {
        let _ = app.emit(event_name, payload);
    }
}

fn emit_inspect_result_batch(app: Option<&AppHandle>, payload: InspectResultBatchEvent) {
    if let Some(app) = app {
        let _ = app.emit(INSPECT_RESULT_BATCH_EVENT, payload);
    }
}

async fn inner_load_auth_directory(
    request: AuthRegistryRequest,
    app: Option<&AppHandle>,
) -> Result<InspectSummary> {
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
        },
    );

    for chunk in source_files.chunks(batch_size) {
        let entries = parse_auth_registry_entries_chunk(chunk.to_vec(), now, false).await?;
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
        },
    );

    Ok(InspectSummary {
        total,
        results: Vec::new(),
        counts,
    })
}

fn inner_move_auth_files_to_trash(request: TrashMoveRequest) -> Result<TrashMoveSummary> {
    if request.trash_dir.trim().is_empty() {
        return Err(anyhow!("废纸箱目录不能为空"));
    }

    let trash_dir = PathBuf::from(&request.trash_dir);
    fs::create_dir_all(&trash_dir)
        .with_context(|| format!("创建废纸箱目录失败: {}", trash_dir.display()))?;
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
fn build_auth_registry(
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

async fn parse_auth_registry_entries_chunk(
    paths: Vec<PathBuf>,
    now: DateTime<Utc>,
    keep_content: bool,
) -> Result<Vec<LocalAuthEntry>> {
    let mut indexed = stream::iter(paths.into_iter().enumerate().map(|(index, path)| {
        let now = now.clone();
        async move {
            let entry = tokio::task::spawn_blocking(move || {
                parse_auth_registry_entry(path, now, keep_content)
            })
            .await
            .map_err(|error| anyhow!("认证文件解析任务失败: {error}"))?;
            Ok::<(usize, LocalAuthEntry), anyhow::Error>((index, entry))
        }
    }))
    .buffer_unordered(AUTH_REGISTRY_PARSE_CONCURRENCY)
    .collect::<Vec<_>>()
    .await
    .into_iter()
    .collect::<Result<Vec<_>>>()?;

    indexed.sort_by_key(|(index, _)| *index);
    Ok(indexed.into_iter().map(|(_, entry)| entry).collect())
}

fn apply_duplicate_marker(record: &mut AuthFileRecord, seen: &mut BTreeMap<String, String>) {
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

fn load_group_for_record(record: &AuthFileRecord) -> (String, String) {
    match record.status.as_str() {
        "ready" => ("pending".into(), "认证文件已加载，等待巡检".into()),
        "disabled" => ("disabled".into(), "认证文件已禁用，默认跳过巡检".into()),
        "expired" => ("expired".into(), "认证元数据已过期，需要重新登录".into()),
        "duplicate" => ("duplicate".into(), "重复账号，默认跳过巡检".into()),
        "invalid" => ("invalid".into(), record.status_message.clone()),
        _ => ("invalid".into(), record.status_message.clone()),
    }
}

struct ConvertAccounts {
    source_files_len: usize,
    accounts: Vec<Value>,
    duplicates_skipped: usize,
    skipped_invalid: usize,
    issues: Vec<String>,
}

#[derive(Clone)]
struct OutputPathCandidate {
    path: PathBuf,
    source: String,
}

fn build_convert_accounts(request: &ConvertRequest, now: DateTime<Utc>) -> Result<ConvertAccounts> {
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

fn inner_check_output_conflicts(request: &OutputConflictRequest) -> Result<OutputConflictSummary> {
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

fn ensure_no_output_conflicts(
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

fn detect_output_conflicts(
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

fn normalize_output_key(path: &Path) -> Result<String> {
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

fn candidate(path: PathBuf, source: &str) -> OutputPathCandidate {
    OutputPathCandidate {
        path,
        source: source.to_string(),
    }
}

fn convert_output_candidates_for_count(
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

fn reverse_output_plan(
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

fn reverse_output_candidates_for_accounts(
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

fn normalized_reverse_batch_size(batch_size: Option<usize>) -> Option<usize> {
    batch_size.map(|size| size.clamp(1, MAX_REVERSE_BATCH_SIZE))
}

fn reverse_output_path(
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

fn reverse_progress_counts(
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

fn split_output_candidates(request: &SplitRequest) -> Result<Vec<OutputPathCandidate>> {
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

fn split_output_path_candidates(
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

fn inner_convert_to_sub2api(request: ConvertRequest) -> Result<ConvertSummary> {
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
fn inner_sub2api_to_cpa(request: ReverseRequest) -> Result<ReverseSummary> {
    inner_sub2api_to_cpa_with_progress(request, None)
}

fn inner_sub2api_to_cpa_with_progress(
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

fn inner_split_sub2api(request: SplitRequest) -> Result<SplitSummary> {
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

fn inner_preview_sub2api(request: PreviewSub2apiRequest) -> Sub2apiPreviewSummary {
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

async fn inner_inspect_codex_accounts(
    request: InspectRequest,
    app: Option<&AppHandle>,
) -> Result<InspectSummary> {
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
        },
    );

    for chunk in source_files.chunks(auth_registry_batch_size(None)) {
        let parsed_entries = parse_auth_registry_entries_chunk(chunk.to_vec(), now, true).await?;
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
            },
        );
    }

    let mut tokens = Vec::new();
    let mut preflight_results = Vec::new();

    for entry in entries {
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
        },
    );

    for chunk in preflight_results.chunks(batch_size) {
        let batch = chunk.to_vec();
        for result in &batch {
            *counts.entry(result.group.clone()).or_insert(0usize) += 1;
        }
        processed += batch.len();
        results.extend(batch.clone());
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

    let mut inspected_stream = stream::iter(tokens.into_iter().map(|token| {
        let client = client.clone();
        async move { inspect_one_account(&client, token, threshold).await }
    }))
    .buffer_unordered(concurrency);
    let mut batch = Vec::new();

    while let Some(result) = inspected_stream.next().await {
        *counts.entry(result.group.clone()).or_insert(0usize) += 1;
        processed += 1;
        results.push(result.clone());
        batch.push(result);
        if batch.len() >= batch_size {
            emit_inspect_result_batch(
                app,
                InspectResultBatchEvent {
                    task_id: task_id.clone(),
                    processed,
                    total,
                    counts: counts.clone(),
                    results: std::mem::take(&mut batch),
                    message: format!("已巡检 {processed}/{total} 个账号"),
                },
            );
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
                },
            );
        }
    }

    if !batch.is_empty() {
        emit_inspect_result_batch(
            app,
            InspectResultBatchEvent {
                task_id: task_id.clone(),
                processed,
                total,
                counts: counts.clone(),
                results: std::mem::take(&mut batch),
                message: format!("已巡检 {processed}/{total} 个账号"),
            },
        );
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
        },
    );

    Ok(InspectSummary {
        total: results.len(),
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

async fn inspect_one_account(client: &Client, token: ParsedToken, threshold: f64) -> InspectResult {
    inspect_one_account_with_urls(client, token, threshold, CODEX_USAGE_URL, CODEX_TOKEN_URL).await
}

async fn inspect_one_account_with_urls(
    client: &Client,
    mut token: ParsedToken,
    threshold: f64,
    usage_url: &str,
    token_url: &str,
) -> InspectResult {
    let mut refresh_status = None;
    let mut refresh_message = None;
    let refreshed = false;

    if should_refresh_before_usage(&token) {
        match refresh_token_for_inspection(client, token_url, &mut token).await {
            Ok(message) => {
                refresh_status = Some("success".into());
                refresh_message = Some(message);
            }
            Err(error) => {
                return result_from_record_with_usage_and_refresh(
                    token.auth_file,
                    "invalidated".into(),
                    None,
                    format!(
                        "刷新失败，需重新登录：{}",
                        short_error_detail(&error.to_string())
                    ),
                    None,
                    UsageWindows::default(),
                    Some("failed".into()),
                    Some("刷新失败，需重新登录".into()),
                    DiagnosticInfo::from_local_error("refresh_failed", &error.to_string()),
                );
            }
        }
    }

    let first_probe = request_codex_usage(client, usage_url, &token).await;
    let first_probe = match first_probe {
        Ok(probe) => probe,
        Err(error) => {
            return result_from_record_with_usage_and_refresh(
                token.auth_file,
                "error".into(),
                None,
                error.to_string(),
                None,
                UsageWindows::default(),
                refresh_status,
                refresh_message,
                DiagnosticInfo::from_local_error("network_error", &error.to_string()),
            );
        }
    };

    let first_classification = classify_codex(
        first_probe.status_code,
        &first_probe.body_json,
        &first_probe.body_text,
        threshold,
    );
    if should_retry_after_refresh(&first_classification, refreshed, &token) {
        match refresh_token_for_inspection(client, token_url, &mut token).await {
            Ok(message) => {
                refresh_status = Some("success".into());
                refresh_message = Some(message);
            }
            Err(error) => {
                return result_from_record_with_usage_and_refresh(
                    token.auth_file,
                    first_classification.group,
                    first_classification.used_percent,
                    format!(
                        "刷新失败，需重新登录：{}",
                        short_error_detail(&error.to_string())
                    ),
                    Some(first_probe.status_code),
                    first_classification.usage,
                    Some("failed".into()),
                    Some("刷新失败，需重新登录".into()),
                    merge_refresh_failure_diagnostic(
                        first_classification.diagnostic,
                        &error.to_string(),
                    ),
                );
            }
        }

        match request_codex_usage(client, usage_url, &token).await {
            Ok(second_probe) => {
                let second_classification = classify_codex(
                    second_probe.status_code,
                    &second_probe.body_json,
                    &second_probe.body_text,
                    threshold,
                );
                return result_from_record_with_usage_and_refresh(
                    token.auth_file,
                    second_classification.group,
                    second_classification.used_percent,
                    second_classification.reason,
                    Some(second_probe.status_code),
                    second_classification.usage,
                    refresh_status,
                    refresh_message,
                    second_classification.diagnostic,
                );
            }
            Err(error) => {
                return result_from_record_with_usage_and_refresh(
                    token.auth_file,
                    "error".into(),
                    None,
                    error.to_string(),
                    None,
                    UsageWindows::default(),
                    refresh_status,
                    refresh_message,
                    DiagnosticInfo::from_local_error("network_error", &error.to_string()),
                );
            }
        }
    }

    result_from_record_with_usage_and_refresh(
        token.auth_file,
        first_classification.group,
        first_classification.used_percent,
        first_classification.reason,
        Some(first_probe.status_code),
        first_classification.usage,
        refresh_status,
        refresh_message,
        first_classification.diagnostic,
    )
}

fn should_refresh_before_usage(token: &ParsedToken) -> bool {
    if token.access_token.trim().is_empty() {
        return !token.refresh_token.trim().is_empty();
    }
    token
        .expires_at
        .map(|expires_at| {
            expires_at <= Utc::now() + ChronoDuration::seconds(ACCESS_TOKEN_REFRESH_LEEWAY_SECS)
        })
        .unwrap_or(false)
        && !token.refresh_token.trim().is_empty()
}

fn should_retry_after_refresh(
    classification: &CodexClassification,
    refreshed: bool,
    token: &ParsedToken,
) -> bool {
    !refreshed
        && !token.refresh_token.trim().is_empty()
        && matches!(classification.group.as_str(), "expired" | "invalidated")
}

async fn request_codex_usage(
    client: &Client,
    usage_url: &str,
    token: &ParsedToken,
) -> Result<UsageProbeResponse> {
    if token.access_token.trim().is_empty() {
        return Err(anyhow!("缺少 access_token，无法请求 usage"));
    }
    if token.account_id.trim().is_empty() {
        return Err(anyhow!(
            "缺少 account_id/chatgpt_account_id，无法请求 usage"
        ));
    }

    let response = client
        .get(usage_url)
        .header("Content-Type", "application/json")
        .bearer_auth(&token.access_token)
        .header("Chatgpt-Account-Id", &token.account_id)
        .send()
        .await
        .context("usage 请求失败")?;
    let status_code = response.status().as_u16();
    let body_text = response.text().await.unwrap_or_default();
    let body_json = serde_json::from_str::<Value>(&body_text).unwrap_or(Value::Null);

    Ok(UsageProbeResponse {
        status_code,
        body_text,
        body_json,
    })
}

async fn refresh_token_for_inspection(
    client: &Client,
    token_url: &str,
    token: &mut ParsedToken,
) -> Result<String> {
    if token.refresh_token.trim().is_empty() {
        return Err(anyhow!("缺少 refresh_token"));
    }
    let refreshed = refresh_codex_token(client, token_url, &token.refresh_token).await?;
    apply_refreshed_token(token, refreshed);
    Ok("本次临时刷新成功".into())
}

async fn refresh_codex_token(
    client: &Client,
    token_url: &str,
    refresh_token: &str,
) -> Result<RefreshedCodexToken> {
    let response = client
        .post(token_url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("Accept", "application/json")
        .form(&[
            ("client_id", CODEX_CLIENT_ID),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("scope", "openid profile email"),
        ])
        .send()
        .await
        .context("token refresh 请求失败")?;
    let status_code = response.status().as_u16();
    let body_text = response.text().await.unwrap_or_default();
    if !(200..300).contains(&status_code) {
        return Err(anyhow!(
            "token refresh HTTP {status_code}: {}",
            short_error_detail(&body_text)
        ));
    }
    let body_json: Value =
        serde_json::from_str(&body_text).context("token refresh 响应 JSON 解析失败")?;
    let access_token = str_field(&body_json, "access_token")
        .ok_or_else(|| anyhow!("token refresh 响应缺少 access_token"))?;
    let id_token = str_field(&body_json, "id_token").unwrap_or_default();
    let refreshed_refresh_token = str_field(&body_json, "refresh_token").unwrap_or_default();
    let token_type = str_field(&body_json, "token_type").unwrap_or_else(|| "Bearer".into());
    let id_claims = decode_jwt_payload(&id_token).unwrap_or(Value::Null);
    let auth_claims = id_claims.get(AUTH_CLAIM_KEY).unwrap_or(&Value::Null);
    let account_id = str_field(auth_claims, "chatgpt_account_id")
        .or_else(|| str_field(&id_claims, "chatgpt_account_id"))
        .unwrap_or_default();
    let email = str_field(&id_claims, "email").unwrap_or_default();
    let expires_at = int_field(&body_json, "expires_in")
        .map(|expires_in| Utc::now() + ChronoDuration::seconds(expires_in));

    Ok(RefreshedCodexToken {
        access_token,
        refresh_token: refreshed_refresh_token,
        id_token,
        token_type,
        account_id,
        email,
        expires_at,
    })
}

fn apply_refreshed_token(token: &mut ParsedToken, refreshed: RefreshedCodexToken) {
    token.access_token = refreshed.access_token;
    if !refreshed.refresh_token.trim().is_empty() {
        token.refresh_token = refreshed.refresh_token;
    }
    if !refreshed.id_token.trim().is_empty() {
        token.id_token = refreshed.id_token;
    }
    if !refreshed.token_type.trim().is_empty() {
        token.token_type = refreshed.token_type;
    }
    if !refreshed.account_id.trim().is_empty() {
        token.account_id = refreshed.account_id.clone();
        token.auth_file.account_id = refreshed.account_id;
    }
    if !refreshed.email.trim().is_empty() {
        token.email = refreshed.email.clone();
        token.auth_file.email = refreshed.email;
    }
    if let Some(expires_at) = refreshed.expires_at {
        token.expires_at = Some(expires_at);
        token.auth_file.expires_at = Some(expires_at.to_rfc3339());
    }
}

fn short_error_detail(value: &str) -> String {
    let normalized = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.chars().count() <= 180 {
        return normalized;
    }
    normalized.chars().take(180).collect::<String>() + "..."
}

fn merge_refresh_failure_diagnostic(
    mut diagnostic: DiagnosticInfo,
    message: &str,
) -> DiagnosticInfo {
    diagnostic.error_type = Some("refresh_failed".into());
    diagnostic.message = Some(format!(
        "刷新失败，需重新登录：{}",
        short_error_detail(message)
    ));
    diagnostic
}

fn infer_error_code(status_code: u16, body_text: &str) -> Option<String> {
    let lower = body_text.to_ascii_lowercase();
    if status_code == 402 && lower.contains("deactivated_workspace") {
        return Some("deactivated_workspace".into());
    }
    if status_code == 401 {
        if lower.contains("token is expired") || lower.contains("authentication token is expired") {
            return Some("token_expired".into());
        }
        if lower.contains("token has been invalidated") || lower.contains("token is invalidated") {
            return Some("token_invalidated".into());
        }
        return Some("unauthorized".into());
    }
    if is_quota_response_text(&lower) {
        return Some("quota_exhausted".into());
    }
    if status_code >= 400 {
        return Some(format!("http_{status_code}"));
    }
    None
}

fn is_quota_response_text(lower_body_text: &str) -> bool {
    lower_body_text.contains("quota exhausted")
        || lower_body_text.contains("limit reached")
        || lower_body_text.contains("payment_required")
        || lower_body_text.contains("usage_limit_reached")
}

fn normalize_raw_response(body_json: &Value, body_text: &str) -> Option<String> {
    if body_json.is_object() || body_json.is_array() {
        serde_json::to_string_pretty(body_json).ok()
    } else if !body_text.trim().is_empty() {
        Some(body_text.to_string())
    } else {
        None
    }
    .map(|value| {
        if value.chars().count() > 4000 {
            value.chars().take(4000).collect::<String>() + "\n..."
        } else {
            value
        }
    })
}

fn classify_codex(
    status_code: u16,
    body_json: &Value,
    body_text: &str,
    threshold: f64,
) -> CodexClassification {
    let body_lower = body_text.to_ascii_lowercase();
    let diagnostic = DiagnosticInfo::from_upstream(status_code, body_json, body_text);
    if status_code == 402 && body_lower.contains("deactivated_workspace") {
        return CodexClassification {
            group: "deactivated".into(),
            used_percent: None,
            reason: "接口返回 402，工作区已停用，建议删除账号".into(),
            usage: UsageWindows::default(),
            diagnostic,
        };
    }
    if status_code == 401 {
        if body_lower.contains("token is expired") {
            return CodexClassification {
                group: "expired".into(),
                used_percent: None,
                reason: "接口返回 401，登录已过期，建议重新登录账号".into(),
                usage: UsageWindows::default(),
                diagnostic,
            };
        }
        if body_lower.contains("token has been invalidated")
            || body_lower.contains("token is invalidated")
        {
            return CodexClassification {
                group: "invalidated".into(),
                used_percent: None,
                reason: "接口返回 401，认证令牌已失效，建议重新登录账号".into(),
                usage: UsageWindows::default(),
                diagnostic,
            };
        }
        return CodexClassification {
            group: "invalidated".into(),
            used_percent: None,
            reason: "接口返回 401，认证失败，建议重新登录账号".into(),
            usage: UsageWindows::default(),
            diagnostic,
        };
    }
    if status_code == 402 || status_code == 429 || is_quota_response_text(&body_lower) {
        return CodexClassification {
            group: "exhausted".into(),
            used_percent: None,
            reason: if status_code == 429 {
                "接口返回 429，用量或频率达到限制，建议禁用账号".into()
            } else {
                format!("接口返回 HTTP {status_code}，额度已耗尽，建议禁用账号")
            },
            usage: UsageWindows::default(),
            diagnostic,
        };
    }
    if !(200..300).contains(&status_code) {
        return CodexClassification {
            group: "error".into(),
            used_percent: None,
            reason: format!("接口返回 HTTP {status_code}，建议查看原始响应"),
            usage: UsageWindows::default(),
            diagnostic,
        };
    }

    let rate_limit = body_json
        .get("rate_limit")
        .or_else(|| body_json.get("rateLimit"))
        .unwrap_or(&Value::Null);
    let primary = rate_limit
        .get("primary_window")
        .or_else(|| rate_limit.get("primaryWindow"))
        .unwrap_or(&Value::Null);
    let secondary = rate_limit
        .get("secondary_window")
        .or_else(|| rate_limit.get("secondaryWindow"))
        .or_else(|| rate_limit.get("weekly_window"))
        .or_else(|| rate_limit.get("weeklyWindow"))
        .unwrap_or(&Value::Null);
    let used_percent = number_field(primary, "used_percent")
        .or_else(|| number_field(primary, "usedPercent"))
        .or_else(|| number_field(body_json, "used_percent"))
        .or_else(|| number_field(body_json, "usedPercent"));
    let usage = UsageWindows {
        primary_used_percent: used_percent,
        primary_reset_at: reset_time_field(primary).or_else(|| reset_time_field(body_json)),
        secondary_used_percent: number_field(secondary, "used_percent")
            .or_else(|| number_field(secondary, "usedPercent")),
        secondary_reset_at: reset_time_field(secondary),
        plan_type: resolve_usage_plan_type(body_json),
    };
    let allowed = bool_field(body_json, "allowed").or_else(|| bool_field(rate_limit, "allowed"));
    let limit_reached = bool_field(body_json, "limit_reached")
        .or_else(|| bool_field(body_json, "limitReached"))
        .or_else(|| bool_field(rate_limit, "limit_reached"))
        .or_else(|| bool_field(rate_limit, "limitReached"));
    let primary_over_threshold = used_percent
        .map(|value| value >= threshold)
        .unwrap_or(false);
    let secondary_used_percent = usage.secondary_used_percent;
    let secondary_over_threshold = secondary_used_percent
        .map(|value| value >= threshold)
        .unwrap_or(false);

    if secondary_used_percent.is_some() {
        if secondary_over_threshold {
            return CodexClassification {
                group: "exhausted".into(),
                used_percent,
                reason: "周额度达到阈值，建议禁用账号".into(),
                usage,
                diagnostic: DiagnosticInfo::default(),
            };
        }
        if primary_over_threshold {
            return CodexClassification {
                group: "available".into(),
                used_percent,
                reason: "5 小时额度达到阈值，但周额度仍可用，暂不禁用账号".into(),
                usage,
                diagnostic: DiagnosticInfo::default(),
            };
        }
        return CodexClassification {
            group: "available".into(),
            used_percent,
            reason: "周额度仍可用，无需处理".into(),
            usage,
            diagnostic: DiagnosticInfo::default(),
        };
    }

    let legacy_exhausted = allowed == Some(false)
        || limit_reached == Some(true)
        || body_lower.contains("quota exhausted")
        || body_lower.contains("limit reached")
        || body_lower.contains("payment_required")
        || primary_over_threshold;

    if legacy_exhausted {
        return CodexClassification {
            group: "exhausted".into(),
            used_percent,
            reason: if primary_over_threshold {
                format!("用量达到阈值 {threshold:.0}%")
            } else {
                "配额已耗尽".into()
            },
            usage,
            diagnostic: DiagnosticInfo::default(),
        };
    }
    CodexClassification {
        group: "available".into(),
        used_percent,
        reason: "可用".into(),
        usage,
        diagnostic: DiagnosticInfo::default(),
    }
}

fn parse_source_files_for_sub2api(
    source_files: &[PathBuf],
    now: DateTime<Utc>,
) -> Vec<(usize, std::result::Result<ParsedToken, String>)> {
    if source_files.is_empty() {
        return Vec::new();
    }

    let workers = thread::available_parallelism()
        .map(|value| value.get())
        .unwrap_or(1)
        .clamp(1, source_files.len());
    if workers == 1 {
        return source_files
            .iter()
            .enumerate()
            .map(|(index, path)| (index, parse_source_file_for_sub2api(path, now)))
            .collect();
    }

    let chunk_size = source_files.len().div_ceil(workers);
    let mut parsed = thread::scope(|scope| {
        let mut handles = Vec::new();
        for (chunk_index, chunk) in source_files.chunks(chunk_size).enumerate() {
            handles.push(scope.spawn(move || {
                chunk
                    .iter()
                    .enumerate()
                    .map(|(offset, path)| {
                        let index = chunk_index * chunk_size + offset;
                        (index, parse_source_file_for_sub2api(path, now))
                    })
                    .collect::<Vec<_>>()
            }));
        }

        let mut parsed = Vec::new();
        for handle in handles {
            if let Ok(mut items) = handle.join() {
                parsed.append(&mut items);
            }
        }
        parsed
    });
    parsed.sort_by_key(|(index, _)| *index);
    parsed
}

fn parse_source_file_for_sub2api(
    path: &Path,
    now: DateTime<Utc>,
) -> std::result::Result<ParsedToken, String> {
    let source_name = path.display().to_string();
    fs::read_to_string(path)
        .with_context(|| format!("读取失败: {}", path.display()))
        .and_then(|content| parse_token_json_for_sub2api(&content, &source_name, now))
        .map_err(|error| format!("{error:#}"))
}

fn parse_token_json_for_sub2api(
    content: &str,
    source_name: &str,
    now: DateTime<Utc>,
) -> Result<ParsedToken> {
    parse_token_json_inner(content, source_name, now, false)
}

fn parse_token_json(content: &str, source_name: &str, now: DateTime<Utc>) -> Result<ParsedToken> {
    parse_token_json_inner(content, source_name, now, true)
}

fn parse_token_json_inner(
    content: &str,
    source_name: &str,
    now: DateTime<Utc>,
    strict_inspection: bool,
) -> Result<ParsedToken> {
    let value: Value =
        serde_json::from_str(content).with_context(|| format!("JSON 解析失败: {source_name}"))?;
    let source_path = PathBuf::from(source_name);
    let path = if source_path.as_os_str().is_empty() {
        Path::new(source_name)
    } else {
        source_path.as_path()
    };
    let file_info = file_info(path);
    let auth_file = auth_record_from_value(&value, source_name, path, file_info, now);
    let access_token = str_field(&value, "access_token").unwrap_or_default();
    let refresh_token = str_field(&value, "refresh_token")
        .or_else(|| str_field(&value, "rt"))
        .unwrap_or_default();
    let id_token = str_field(&value, "id_token").unwrap_or_default();

    if auth_file.status == "invalid" {
        return Err(anyhow!("{}", auth_file.status_message));
    }
    if strict_inspection && auth_file.status == "disabled" {
        return Err(anyhow!("认证文件已禁用"));
    }
    if strict_inspection && auth_file.status == "expired" && refresh_token.is_empty() {
        return Err(anyhow!("认证元数据已过期，且缺少 refresh_token"));
    }
    if !is_codex_provider(&auth_file.provider) {
        return Err(anyhow!("不支持的 provider: {}", auth_file.provider));
    }

    if strict_inspection && access_token.is_empty() && refresh_token.is_empty() {
        return Err(anyhow!("缺少 access_token/refresh_token/rt: {source_name}"));
    }
    if !strict_inspection
        && access_token.is_empty()
        && refresh_token.is_empty()
        && id_token.is_empty()
    {
        return Err(anyhow!(
            "缺少 access_token/refresh_token/rt/id_token: {source_name}"
        ));
    }
    let access_claims = decode_jwt_payload(&access_token).unwrap_or(Value::Null);
    let id_claims = decode_jwt_payload(&id_token).unwrap_or(Value::Null);
    let auth_claims = access_claims
        .get(AUTH_CLAIM_KEY)
        .or_else(|| id_claims.get(AUTH_CLAIM_KEY))
        .unwrap_or(&Value::Null);

    let email = non_empty(auth_file.email.clone())
        .or_else(|| str_field(&value, "email"))
        .or_else(|| str_field(&id_claims, "email"))
        .or_else(|| email_hint_from_path(path))
        .ok_or_else(|| anyhow!("缺少 email: {source_name}"))?;
    let account_id = if strict_inspection && refresh_token.is_empty() {
        non_empty(auth_file.account_id.clone())
            .or_else(|| str_field(&value, "account_id"))
            .or_else(|| str_field(&value, "chatgpt_account_id"))
            .or_else(|| str_field(auth_claims, "chatgpt_account_id"))
            .ok_or_else(|| anyhow!("缺少 account_id/chatgpt_account_id: {source_name}"))?
    } else {
        non_empty(auth_file.account_id.clone())
            .or_else(|| str_field(&value, "account_id"))
            .or_else(|| str_field(&value, "chatgpt_account_id"))
            .or_else(|| str_field(auth_claims, "chatgpt_account_id"))
            .unwrap_or_default()
    };
    let expires_at = auth_file
        .expires_at
        .as_deref()
        .and_then(|value| parse_expiry_time(value).ok())
        .or_else(|| {
            int_field(&access_claims, "exp")
                .or_else(|| int_field(&id_claims, "exp"))
                .and_then(|exp| Utc.timestamp_opt(exp, 0).single())
        });
    let expires_in = expires_at
        .map(|value| (value.timestamp() - now.timestamp()).max(0))
        .unwrap_or(0);
    let scope = str_field(&value, "scope")
        .or_else(|| string_or_join_array(access_claims.get("scp")))
        .unwrap_or_default();
    let token_type = str_field(&value, "token_type").unwrap_or_else(|| "Bearer".into());
    let plan_type = resolve_codex_plan_type(&value, &access_claims, &id_claims)
        .or_else(|| auth_file.plan_type.clone())
        .or_else(|| auth_file.account_type.clone())
        .unwrap_or_default();
    let chatgpt_user_id = str_field(auth_claims, "chatgpt_user_id")
        .or_else(|| str_field(auth_claims, "chatgpt_account_user_id"))
        .unwrap_or_default();

    let account = json!({
        "name": email,
        "platform": "openai",
        "type": "oauth",
        "expires_at": expires_at.unwrap_or(now).timestamp(),
        "auto_pause_on_expired": true,
        "concurrency": 10,
        "priority": int_field(&value, "priority").unwrap_or(1),
        "credentials": {
            "access_token": access_token,
            "refresh_token": refresh_token,
            "chatgpt_account_id": account_id,
            "chatgpt_user_id": chatgpt_user_id,
            "email": email,
            "expires_at": expires_at.unwrap_or(now).format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            "expires_in": expires_in,
            "plan_type": plan_type,
            "id_token": id_token,
            "scope": scope,
            "token_type": token_type,
        },
        "extra": {
            "email": email,
            "email_key": email,
            "name": email,
            "source": "tauri_sub2api_forge",
            "source_file": source_name,
            "token_source": str_field(&value, "token_source").unwrap_or_default(),
            "saved_at": str_field(&value, "saved_at").unwrap_or_default(),
            "last_refresh": str_field(&value, "last_refresh").unwrap_or_default(),
        }
    });

    Ok(ParsedToken {
        account,
        email,
        access_token,
        refresh_token,
        id_token,
        token_type,
        expires_at,
        account_id,
        auth_file,
    })
}

fn auth_record_from_value(
    value: &Value,
    source_name: &str,
    path: &Path,
    file_info: (u64, String),
    now: DateTime<Utc>,
) -> AuthFileRecord {
    if value.get("accounts").and_then(Value::as_array).is_some() {
        return invalid_auth_record(
            source_name,
            path,
            file_info,
            "Sub2API 导出文件，不是单账号认证文件".into(),
        );
    }

    let id_token = str_field(value, "id_token").unwrap_or_default();
    let access_token = str_field(value, "access_token").unwrap_or_default();
    let id_claims = decode_jwt_payload(&id_token).unwrap_or(Value::Null);
    let access_claims = decode_jwt_payload(&access_token).unwrap_or(Value::Null);
    let auth_claims = access_claims
        .get(AUTH_CLAIM_KEY)
        .or_else(|| id_claims.get(AUTH_CLAIM_KEY))
        .unwrap_or(&Value::Null);

    let email = str_field(value, "email")
        .or_else(|| str_field(&id_claims, "email"))
        .or_else(|| email_hint_from_path(path))
        .unwrap_or_default();
    let account_id = str_field(value, "account_id")
        .or_else(|| str_field(value, "chatgpt_account_id"))
        .or_else(|| str_field(auth_claims, "chatgpt_account_id"))
        .unwrap_or_default();
    let provider = resolve_provider(value, &access_token, &id_token, &account_id);
    let name = str_field(value, "name")
        .or_else(|| non_empty(email.clone()))
        .unwrap_or_else(|| path_label(path));
    let plan_type = resolve_codex_plan_type(value, &access_claims, &id_claims);
    let account_type = plan_type.clone();
    let account = str_field(value, "account")
        .or_else(|| str_field(auth_claims, "chatgpt_account_name"))
        .or_else(|| non_empty(account_id.clone()));
    let last_refresh = str_field(value, "last_refresh")
        .or_else(|| str_field(value, "lastRefresh"))
        .or_else(|| str_field(value, "saved_at"));
    let expires_at = str_field(value, "expires_at")
        .or_else(|| str_field(value, "expired"))
        .and_then(|text| parse_expiry_time(&text).ok())
        .or_else(|| {
            int_field(&access_claims, "exp")
                .or_else(|| int_field(&id_claims, "exp"))
                .and_then(|exp| Utc.timestamp_opt(exp, 0).single())
        })
        .map(|time| time.to_rfc3339());

    let disabled = bool_field(value, "disabled").unwrap_or(false)
        || str_field(value, "status")
            .map(|status| status.eq_ignore_ascii_case("disabled"))
            .unwrap_or(false);
    let mut unavailable = bool_field(value, "unavailable").unwrap_or(false);
    let mut status = "ready".to_string();
    let mut status_message = "认证文件可巡检".to_string();

    if email.is_empty() && id_token.is_empty() {
        status = "invalid".into();
        status_message = "缺少 email/id_token，无法识别账号".into();
        unavailable = true;
    } else if disabled {
        status = "disabled".into();
        status_message = "认证文件已禁用".into();
        unavailable = true;
    } else if let Some(expiry) = expires_at
        .as_deref()
        .and_then(|text| parse_expiry_time(text).ok())
    {
        if expiry <= now {
            status = "expired".into();
            status_message = "认证元数据已过期".into();
            unavailable = true;
        }
    }

    if provider == "unknown" && status == "ready" {
        status = "invalid".into();
        status_message = "无法识别 provider".into();
        unavailable = true;
    }

    let auth_index = str_field(value, "auth_index")
        .or_else(|| str_field(value, "authIndex"))
        .or_else(|| str_field(value, "id"))
        .unwrap_or_else(|| stable_auth_index(&provider, &email, &account_id, source_name));

    AuthFileRecord {
        auth_index,
        name,
        provider,
        email,
        account_id,
        status,
        status_message,
        disabled,
        unavailable,
        source: "file".into(),
        path: source_name.into(),
        size: file_info.0,
        modtime: file_info.1,
        account_type,
        plan_type,
        account,
        last_refresh,
        expires_at,
    }
}

fn invalid_auth_record(
    source_name: &str,
    path: &Path,
    file_info: (u64, String),
    message: String,
) -> AuthFileRecord {
    let name = token_email_hint(path).unwrap_or_else(|| path_label(path));
    AuthFileRecord {
        auth_index: stable_auth_index("unknown", &name, "", source_name),
        name: name.clone(),
        provider: "unknown".into(),
        email: name,
        account_id: String::new(),
        status: "invalid".into(),
        status_message: message,
        disabled: false,
        unavailable: true,
        source: "file".into(),
        path: source_name.into(),
        size: file_info.0,
        modtime: file_info.1,
        account_type: None,
        plan_type: None,
        account: None,
        last_refresh: None,
        expires_at: None,
    }
}

fn invalid_inline_auth_record(name: &str, message: String) -> AuthFileRecord {
    AuthFileRecord {
        auth_index: stable_auth_index("unknown", name, "", name),
        name: name.into(),
        provider: "unknown".into(),
        email: name.into(),
        account_id: String::new(),
        status: "invalid".into(),
        status_message: message,
        disabled: false,
        unavailable: true,
        source: "inline".into(),
        path: name.into(),
        size: 0,
        modtime: String::new(),
        account_type: None,
        plan_type: None,
        account: None,
        last_refresh: None,
        expires_at: None,
    }
}

fn mark_invalid_record(mut record: AuthFileRecord, message: String) -> AuthFileRecord {
    record.status = "invalid".into();
    record.status_message = message;
    record.unavailable = true;
    record
}

fn result_from_record(
    record: AuthFileRecord,
    group: String,
    used_percent: Option<f64>,
    reason: String,
    status_code: Option<u16>,
) -> InspectResult {
    result_from_record_with_usage(
        record,
        group,
        used_percent,
        reason,
        status_code,
        UsageWindows::default(),
    )
}

fn result_from_record_with_usage(
    record: AuthFileRecord,
    group: String,
    used_percent: Option<f64>,
    reason: String,
    status_code: Option<u16>,
    usage: UsageWindows,
) -> InspectResult {
    result_from_record_with_usage_and_refresh(
        record,
        group,
        used_percent,
        reason,
        status_code,
        usage,
        None,
        None,
        DiagnosticInfo::default(),
    )
}

fn result_from_record_with_usage_and_refresh(
    record: AuthFileRecord,
    group: String,
    used_percent: Option<f64>,
    reason: String,
    status_code: Option<u16>,
    usage: UsageWindows,
    refresh_status: Option<String>,
    refresh_message: Option<String>,
    diagnostic: DiagnosticInfo,
) -> InspectResult {
    let resolved_plan_type = usage
        .plan_type
        .clone()
        .or_else(|| record.plan_type.clone())
        .or_else(|| record.account_type.clone());
    let resolved_account_type = resolved_plan_type
        .clone()
        .or_else(|| record.account_type.clone());

    InspectResult {
        auth_index: record.auth_index,
        name: record.name,
        provider: record.provider,
        email: record.email,
        account_id: record.account_id,
        source: record.source,
        path: record.path,
        size: record.size,
        modtime: record.modtime,
        status: record.status,
        status_message: record.status_message,
        disabled: record.disabled,
        unavailable: record.unavailable,
        account_type: resolved_account_type,
        plan_type: resolved_plan_type,
        account: record.account,
        last_refresh: record.last_refresh,
        expires_at: record.expires_at,
        group,
        used_percent,
        primary_used_percent: usage.primary_used_percent,
        primary_reset_at: usage.primary_reset_at,
        secondary_used_percent: usage.secondary_used_percent,
        secondary_reset_at: usage.secondary_reset_at,
        reason,
        status_code,
        refresh_status,
        refresh_message,
        error_type: diagnostic.error_type,
        error_code: diagnostic.error_code,
        diagnostic_message: diagnostic.message,
        raw_response: diagnostic.raw_response,
    }
}

fn file_info(path: &Path) -> (u64, String) {
    fs::metadata(path)
        .ok()
        .map(|metadata| {
            let modtime = metadata
                .modified()
                .ok()
                .map(DateTime::<Utc>::from)
                .map(|time| time.to_rfc3339())
                .unwrap_or_default();
            (metadata.len(), modtime)
        })
        .unwrap_or((0, String::new()))
}

fn duplicate_key(record: &AuthFileRecord) -> String {
    non_empty(record.auth_index.clone())
        .map_or_else(String::new, |value| format!("auth_index:{}", value.trim()))
}

fn duplicate_status_message(duplicate_key: &str, first_source: &str) -> String {
    let first_file = path_label(Path::new(first_source));
    let auth_index = duplicate_key
        .strip_prefix("auth_index:")
        .unwrap_or(duplicate_key);
    format!(
        "同一 auth_index（{auth_index}）在本次扫描中已出现（首次文件：{first_file}），已跳过重复巡检；不是因为重复选择目录"
    )
}

fn stable_auth_index(provider: &str, email: &str, account_id: &str, path: &str) -> String {
    let input = format!("{provider}|{email}|{account_id}|{path}");
    let mut hash = 14_695_981_039_346_656_037u64;
    for byte in input.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    format!("local-{hash:016x}")
}

fn resolve_provider(value: &Value, access_token: &str, id_token: &str, account_id: &str) -> String {
    let raw = str_field(value, "provider")
        .or_else(|| str_field(value, "type"))
        .or_else(|| str_field(value, "platform"))
        .unwrap_or_default()
        .to_ascii_lowercase();

    if raw.contains("codex") {
        return "codex".into();
    }
    if raw.contains("openai") || raw == "team" || raw == "plus" || raw == "free" {
        return "openai".into();
    }
    if !account_id.is_empty() && (!access_token.is_empty() || !id_token.is_empty()) {
        return "codex".into();
    }
    "unknown".into()
}

fn is_codex_provider(provider: &str) -> bool {
    matches!(provider, "codex" | "openai")
}

struct SplitResult {
    part_files: Vec<String>,
    part_texts: Vec<NamedJsonContent>,
}

fn effective_chunk_size(chunk_size: Option<usize>) -> usize {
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

fn collect_json_files(input_paths: &[String], recursive: bool) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut seen = BTreeSet::new();
    for input in input_paths.iter().filter(|input| !input.trim().is_empty()) {
        let path = PathBuf::from(input);
        if !path.exists() {
            return Err(anyhow!("路径不存在: {input}"));
        }
        let candidates = if path.is_dir() {
            walk_path(&path, recursive)?
        } else {
            vec![path]
        };
        for candidate in candidates
            .into_iter()
            .filter(|p| p.is_file() && is_json_file(p))
        {
            let key = candidate.canonicalize().unwrap_or(candidate.clone());
            if seen.insert(key.clone()) {
                files.push(key);
            }
        }
    }
    Ok(files)
}

fn walk_path(input: &Path, recursive: bool) -> Result<Vec<PathBuf>> {
    if recursive {
        Ok(WalkDir::new(input)
            .into_iter()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path().to_path_buf())
            .collect())
    } else {
        Ok(fs::read_dir(input)?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .collect())
    }
}

fn read_input_json(input_path: Option<&str>, json_content: Option<&str>) -> Result<String> {
    if let Some(content) = json_content.filter(|value| !value.trim().is_empty()) {
        return Ok(content.to_string());
    }
    let path = input_path
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| anyhow!("需要提供文件路径或 JSON 内容"))?;
    Ok(fs::read_to_string(path)?)
}

fn decode_jwt_payload(token: &str) -> Result<Value> {
    let payload = token
        .split('.')
        .nth(1)
        .ok_or_else(|| anyhow!("JWT 格式非法"))?;
    let decoded = URL_SAFE_NO_PAD.decode(payload)?;
    Ok(serde_json::from_slice(&decoded)?)
}

fn parse_expiry_time(value: &str) -> Result<DateTime<Utc>> {
    let value = value.trim();
    if let Ok(parsed) = DateTime::parse_from_rfc3339(value) {
        return Ok(parsed.with_timezone(&Utc));
    }
    for format in ["%Y-%m-%d %H:%M:%S %z", "%Y-%m-%d %H:%M:%S %:z"] {
        if let Ok(parsed) = DateTime::parse_from_str(value, format) {
            return Ok(parsed.with_timezone(&Utc));
        }
    }
    if let Ok(timestamp) = value.parse::<i64>() {
        let seconds = if timestamp > 10_000_000_000 {
            timestamp / 1000
        } else {
            timestamp
        };
        if let Some(parsed) = Utc.timestamp_opt(seconds, 0).single() {
            return Ok(parsed);
        }
    }
    Err(anyhow!("不支持的时间格式: {value}"))
}

fn non_empty(value: String) -> Option<String> {
    if value.trim().is_empty() {
        None
    } else {
        Some(value)
    }
}

fn clean_codex_plan_type(value: Option<String>) -> Option<String> {
    let text = value?.trim().to_string();
    if text.is_empty() {
        return None;
    }
    let normalized = text.to_ascii_lowercase();
    if matches!(
        normalized.as_str(),
        "codex" | "openai" | "oauth" | "unknown" | "bearer"
    ) {
        return None;
    }
    Some(match normalized.as_str() {
        "k12" | "team" | "plus" | "free" | "pro" | "prolite" | "pro-lite" | "pro_lite" => {
            normalized
        }
        _ => text,
    })
}

fn plan_type_from_object(value: &Value) -> Option<String> {
    clean_codex_plan_type(
        str_field(value, "plan_type")
            .or_else(|| str_field(value, "planType"))
            .or_else(|| str_field(value, "account_type"))
            .or_else(|| str_field(value, "accountType")),
    )
}

fn plan_type_from_id_token(value: Option<&Value>) -> Option<String> {
    let value = value?;
    if value.is_object() {
        return plan_type_from_object(value);
    }
    let token = value.as_str()?;
    let claims = decode_jwt_payload(token).ok()?;
    plan_type_from_object(&claims)
}

fn auth_claim_plan_type(value: &Value) -> Option<String> {
    clean_codex_plan_type(str_field(value, "chatgpt_plan_type"))
}

fn nested_object<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get(key).filter(|value| value.is_object())
}

fn resolve_codex_plan_type(
    value: &Value,
    access_claims: &Value,
    id_claims: &Value,
) -> Option<String> {
    let objects = [
        Some(value),
        nested_object(value, "metadata"),
        nested_object(value, "attributes"),
        nested_object(value, "credentials"),
    ];

    for object in objects.into_iter().flatten() {
        if let Some(plan_type) = plan_type_from_object(object) {
            return Some(plan_type);
        }
    }

    for object in objects.into_iter().flatten() {
        if let Some(plan_type) = plan_type_from_id_token(object.get("id_token")) {
            return Some(plan_type);
        }
    }

    plan_type_from_object(id_claims)
        .or_else(|| plan_type_from_object(access_claims))
        .or_else(|| id_claims.get(AUTH_CLAIM_KEY).and_then(auth_claim_plan_type))
        .or_else(|| {
            access_claims
                .get(AUTH_CLAIM_KEY)
                .and_then(auth_claim_plan_type)
        })
}

fn resolve_usage_plan_type(value: &Value) -> Option<String> {
    clean_codex_plan_type(str_field(value, "plan_type").or_else(|| str_field(value, "planType")))
}

fn str_field(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(|value| match value {
        Value::String(text) => Some(text.to_string()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    })
}

fn int_field(value: &Value, key: &str) -> Option<i64> {
    value.get(key).and_then(|value| match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    })
}

fn number_field(value: &Value, key: &str) -> Option<f64> {
    value.get(key).and_then(|value| match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    })
}

fn reset_time_field(value: &Value) -> Option<String> {
    for key in [
        "reset_at",
        "resetAt",
        "resets_at",
        "resetsAt",
        "reset_after",
        "resetAfter",
    ] {
        if let Some(parsed) = string_time_field(value, key) {
            return Some(parsed);
        }
    }
    None
}

fn string_time_field(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(|value| match value {
        Value::Number(number) => number.as_i64().and_then(|timestamp| {
            let seconds = if timestamp > 10_000_000_000 {
                timestamp / 1000
            } else {
                timestamp
            };
            Utc.timestamp_opt(seconds, 0)
                .single()
                .map(|time| time.to_rfc3339())
        }),
        Value::String(text) => parse_expiry_time(text)
            .map(|time| time.to_rfc3339())
            .ok()
            .or_else(|| Some(text.clone())),
        _ => None,
    })
}

fn bool_field(value: &Value, key: &str) -> Option<bool> {
    value.get(key).and_then(|value| match value {
        Value::Bool(flag) => Some(*flag),
        Value::String(text) => text.parse().ok(),
        _ => None,
    })
}

fn string_or_join_array(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.clone()),
        Value::Array(items) => Some(
            items
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" "),
        ),
        _ => None,
    }
}

fn is_json_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.eq_ignore_ascii_case("json"))
        .unwrap_or(false)
}

fn path_label(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| path.display().to_string())
}

fn email_hint_from_path(path: &Path) -> Option<String> {
    let raw = path.file_name()?.to_str()?;
    let mut stem = raw.to_string();
    if stem.to_ascii_lowercase().ends_with(".json") {
        stem.truncate(stem.len().saturating_sub(5));
    }
    let candidate = stem
        .split(|ch: char| ch.is_whitespace() || matches!(ch, '/' | '\\' | '|' | ',' | ';'))
        .find(|part| part.contains('@'))?
        .trim_matches(|ch: char| {
            matches!(
                ch,
                '<' | '>' | '(' | ')' | '[' | ']' | '{' | '}' | '"' | '\''
            )
        })
        .to_string();
    normalize_email_hint(candidate)
}

fn normalize_email_hint(mut candidate: String) -> Option<String> {
    for suffix in [
        ".k12",
        ".plus",
        ".pro",
        ".team",
        ".free",
        ".enterprise",
        ".codex",
        ".openai",
    ] {
        if candidate.to_ascii_lowercase().ends_with(suffix) {
            let next_len = candidate.len().saturating_sub(suffix.len());
            candidate.truncate(next_len);
            break;
        }
    }
    let at_index = candidate.find('@')?;
    if at_index == 0 || at_index + 1 >= candidate.len() || !candidate[at_index + 1..].contains('.')
    {
        return None;
    }
    Some(candidate)
}

fn token_email_hint(path: &Path) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let value: Value = serde_json::from_str(&content).ok()?;
    str_field(&value, "email").or_else(|| email_hint_from_path(path))
}

fn ensure_parent_dir(path: &Path) -> Result<()> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

fn unique_trash_destination(trash_dir: &Path, source: &Path) -> PathBuf {
    let file_name = source
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("auth.json");
    let mut destination = trash_dir.join(file_name);
    if !destination.exists() {
        return destination;
    }

    let stem = source
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("auth");
    let extension = source
        .extension()
        .and_then(|name| name.to_str())
        .unwrap_or("json");
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ");
    let mut index = 1usize;
    loop {
        destination = trash_dir.join(format!("{stem}-trashed-{stamp}-{index}.{extension}"));
        if !destination.exists() {
            return destination;
        }
        index += 1;
    }
}

fn safe_file_name(value: &str) -> String {
    value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '@' | '.' | '_' | '-') {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_jwt(claims: Value) -> String {
        let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"none","typ":"JWT"}"#);
        let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap());
        format!("{header}.{payload}.")
    }

    fn token_json(email: &str, account_id: &str) -> Value {
        let access_token = fake_jwt(json!({
            "exp": 32_503_680_000_i64,
            AUTH_CLAIM_KEY: {
                "chatgpt_account_id": account_id,
                "chatgpt_plan_type": "team"
            }
        }));
        let id_token = fake_jwt(json!({
            "exp": 32_503_680_000_i64,
            "email": email
        }));
        json!({
            "type": "codex",
            "email": email,
            "expired": "2999-07-14 09:19:56 +0800",
            "id_token": id_token,
            "account_id": account_id,
            "access_token": access_token,
            "last_refresh": "2999-07-01T00:00:00Z"
        })
    }

    fn token_json_without_plan(email: &str, account_id: &str) -> Value {
        let access_token = fake_jwt(json!({
            "exp": 32_503_680_000_i64,
            AUTH_CLAIM_KEY: {
                "chatgpt_account_id": account_id
            }
        }));
        let id_token = fake_jwt(json!({
            "exp": 32_503_680_000_i64,
            "email": email
        }));
        json!({
            "type": "codex",
            "email": email,
            "expired": "2999-07-14 09:19:56 +0800",
            "id_token": id_token,
            "account_id": account_id,
            "access_token": access_token,
            "last_refresh": "2999-07-01T00:00:00Z"
        })
    }

    #[test]
    fn metadata_accepts_cpa_expiry_without_refresh_token() {
        let value = token_json("person@example.com", "acct-1");
        let record = auth_record_from_value(
            &value,
            "auth.json",
            Path::new("auth.json"),
            (7146, String::new()),
            Utc.timestamp_opt(0, 0).single().unwrap(),
        );

        assert_eq!(record.email, "person@example.com");
        assert_eq!(record.provider, "codex");
        assert_eq!(record.status, "ready");
        assert!(record
            .expires_at
            .unwrap()
            .starts_with("2999-07-14T01:19:56"));

        let parsed = parse_token_json(
            &serde_json::to_string(&value).unwrap(),
            "auth.json",
            Utc.timestamp_opt(0, 0).single().unwrap(),
        )
        .unwrap();
        assert_eq!(parsed.email, "person@example.com");
        assert_eq!(parsed.account_id, "acct-1");
    }

    #[test]
    fn metadata_resolves_plan_type_without_using_provider_type() {
        let mut value = token_json_without_plan("k12@example.com", "acct-k12");
        value["access_token"] = json!(fake_jwt(json!({
            "exp": 32_503_680_000_i64,
            AUTH_CLAIM_KEY: {
                "chatgpt_account_id": "acct-k12",
                "chatgpt_plan_type": "k12"
            }
        })));

        let record = auth_record_from_value(
            &value,
            "k12.json",
            Path::new("k12.json"),
            (7146, String::new()),
            Utc.timestamp_opt(0, 0).single().unwrap(),
        );

        assert_eq!(record.provider, "codex");
        assert_eq!(record.plan_type.as_deref(), Some("k12"));
        assert_eq!(record.account_type.as_deref(), Some("k12"));

        let parsed = parse_token_json(
            &serde_json::to_string(&value).unwrap(),
            "k12.json",
            Utc.timestamp_opt(0, 0).single().unwrap(),
        )
        .unwrap();
        assert_eq!(
            parsed.account["credentials"]["plan_type"].as_str(),
            Some("k12")
        );
    }

    #[test]
    fn metadata_supports_plan_type_variants_and_ignores_codex_type() {
        let now = Utc.timestamp_opt(0, 0).single().unwrap();

        let mut root_plan = token_json_without_plan("root-plan@example.com", "acct-root-plan");
        root_plan["planType"] = json!("K12");
        let root_record = auth_record_from_value(
            &root_plan,
            "root-plan.json",
            Path::new("root-plan.json"),
            (7146, String::new()),
            now,
        );
        assert_eq!(root_record.plan_type.as_deref(), Some("k12"));

        let mut snake_plan = token_json_without_plan("snake-plan@example.com", "acct-snake-plan");
        snake_plan["plan_type"] = json!("k12");
        let snake_record = auth_record_from_value(
            &snake_plan,
            "snake-plan.json",
            Path::new("snake-plan.json"),
            (7146, String::new()),
            now,
        );
        assert_eq!(snake_record.plan_type.as_deref(), Some("k12"));

        let mut id_token_plan = token_json_without_plan("id-plan@example.com", "acct-id-plan");
        id_token_plan["id_token"] = json!(fake_jwt(json!({
            "email": "id-plan@example.com",
            "plan_type": "k12"
        })));
        let id_record = auth_record_from_value(
            &id_token_plan,
            "id-plan.json",
            Path::new("id-plan.json"),
            (7146, String::new()),
            now,
        );
        assert_eq!(id_record.plan_type.as_deref(), Some("k12"));

        let no_plan = token_json_without_plan("no-plan@example.com", "acct-no-plan");
        let no_plan_record = auth_record_from_value(
            &no_plan,
            "no-plan.json",
            Path::new("no-plan.json"),
            (7146, String::new()),
            now,
        );
        assert_eq!(no_plan_record.provider, "codex");
        assert_eq!(no_plan_record.plan_type, None);
        assert_eq!(no_plan_record.account_type, None);
    }

    #[test]
    fn strict_inspection_accepts_refresh_token_without_access_token() {
        let mut value = token_json("refresh-only@example.com", "acct-refresh-only");
        value.as_object_mut().unwrap().remove("access_token");
        value["rt"] = json!("refresh-token");
        value["expired"] = json!("2000-01-01 00:00:00 +0000");

        let parsed = parse_token_json(
            &serde_json::to_string(&value).unwrap(),
            "refresh-only.json",
            Utc.timestamp_opt(0, 0).single().unwrap(),
        )
        .unwrap();

        assert_eq!(parsed.access_token, "");
        assert_eq!(parsed.refresh_token, "refresh-token");
        assert_eq!(parsed.account_id, "acct-refresh-only");
    }

    #[test]
    fn metadata_falls_back_to_email_from_k12_file_name() {
        let mut value = token_json("ignored@example.com", "acct-file-name");
        value.as_object_mut().unwrap().remove("email");
        value.as_object_mut().unwrap().remove("id_token");
        let path = Path::new("CatherineChandler3378+2fd2csfv@outlook.com.k12.json");

        let record = auth_record_from_value(
            &value,
            path.to_string_lossy().as_ref(),
            path,
            (10, String::new()),
            Utc.timestamp_opt(0, 0).single().unwrap(),
        );
        let parsed = parse_token_json(
            &serde_json::to_string(&value).unwrap(),
            path.to_string_lossy().as_ref(),
            Utc.timestamp_opt(0, 0).single().unwrap(),
        )
        .unwrap();

        assert_eq!(record.email, "CatherineChandler3378+2fd2csfv@outlook.com");
        assert_eq!(parsed.email, "CatherineChandler3378+2fd2csfv@outlook.com");
    }

    #[test]
    fn metadata_marks_disabled_auth_files() {
        let mut value = token_json("disabled@example.com", "acct-disabled");
        value["disabled"] = json!(true);
        let record = auth_record_from_value(
            &value,
            "disabled.json",
            Path::new("disabled.json"),
            (10, String::new()),
            Utc.timestamp_opt(0, 0).single().unwrap(),
        );

        assert_eq!(record.status, "disabled");
        assert!(record.unavailable);
    }

    #[test]
    fn metadata_rejects_sub2api_export_as_auth_file() {
        let value = json!({ "accounts": [] });
        let record = auth_record_from_value(
            &value,
            "sub2api.json",
            Path::new("sub2api.json"),
            (10, String::new()),
            Utc.timestamp_opt(0, 0).single().unwrap(),
        );

        assert_eq!(record.status, "invalid");
        assert!(record.status_message.contains("Sub2API"));
    }

    #[tokio::test]
    async fn load_auth_directory_returns_counts_without_result_payload() {
        let root = std::env::temp_dir().join(format!(
            "sub2api-auth-load-summary-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("a.json"),
            serde_json::to_string(&token_json("a@example.com", "acct-a")).unwrap(),
        )
        .unwrap();
        fs::write(
            root.join("b.json"),
            serde_json::to_string(&token_json("b@example.com", "acct-b")).unwrap(),
        )
        .unwrap();

        let summary = inner_load_auth_directory(
            AuthRegistryRequest {
                input_path: root.display().to_string(),
                recursive: false,
                task_id: None,
                batch_size: None,
            },
            None,
        )
        .await
        .unwrap();

        let _ = fs::remove_dir_all(&root);
        assert_eq!(summary.total, 2);
        assert_eq!(summary.counts.get("pending"), Some(&2));
        assert!(summary.results.is_empty());
    }

    #[test]
    fn registry_keeps_gmail_aliases_with_same_account_id() {
        let root = std::env::temp_dir().join(format!(
            "sub2api-auth-registry-alias-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("chatgpt_1_20260704T012354Z.json"),
            serde_json::to_string(&token_json("ti.miwowhorahora10086@gmail.com", "acct-same"))
                .unwrap(),
        )
        .unwrap();
        fs::write(
            root.join("chatgpt_1_20260704T012651Z.json"),
            serde_json::to_string(&token_json("timi.wowhorahora10086@gmail.com", "acct-same"))
                .unwrap(),
        )
        .unwrap();

        let entries = build_auth_registry(
            &[root.display().to_string()],
            false,
            Utc.timestamp_opt(0, 0).single().unwrap(),
            false,
        )
        .unwrap();
        let duplicate_count = entries
            .iter()
            .filter(|entry| entry.record.status == "duplicate")
            .count();

        let _ = fs::remove_dir_all(&root);
        assert_eq!(entries.len(), 2);
        assert_eq!(duplicate_count, 0);
        assert!(entries.iter().all(|entry| entry.record.status == "ready"));
    }

    #[test]
    fn registry_keeps_same_email_when_local_auth_index_differs() {
        let root = std::env::temp_dir().join(format!(
            "sub2api-auth-registry-same-email-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("a.json"),
            serde_json::to_string(&token_json("same@example.com", "acct-same")).unwrap(),
        )
        .unwrap();
        fs::write(
            root.join("b.json"),
            serde_json::to_string(&token_json("same@example.com", "acct-same")).unwrap(),
        )
        .unwrap();

        let entries = build_auth_registry(
            &[root.display().to_string()],
            false,
            Utc.timestamp_opt(0, 0).single().unwrap(),
            false,
        )
        .unwrap();
        let duplicate_count = entries
            .iter()
            .filter(|entry| entry.record.status == "duplicate")
            .count();

        let _ = fs::remove_dir_all(&root);
        assert_eq!(entries.len(), 2);
        assert_eq!(duplicate_count, 0);
        assert!(entries.iter().all(|entry| entry.record.status == "ready"));
        assert_ne!(entries[0].record.auth_index, entries[1].record.auth_index);
    }

    #[test]
    fn registry_marks_duplicate_auth_index() {
        let root = std::env::temp_dir().join(format!(
            "sub2api-auth-registry-auth-index-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let mut first = token_json("first@example.com", "acct-first");
        first["auth_index"] = json!("shared-auth-index");
        let mut second = token_json("second@example.com", "acct-second");
        second["auth_index"] = json!("shared-auth-index");
        fs::write(root.join("a.json"), serde_json::to_string(&first).unwrap()).unwrap();
        fs::write(root.join("b.json"), serde_json::to_string(&second).unwrap()).unwrap();

        let entries = build_auth_registry(
            &[root.display().to_string()],
            false,
            Utc.timestamp_opt(0, 0).single().unwrap(),
            false,
        )
        .unwrap();
        let duplicate_count = entries
            .iter()
            .filter(|entry| entry.record.status == "duplicate")
            .count();
        let duplicate = entries
            .iter()
            .find(|entry| entry.record.status == "duplicate")
            .unwrap();

        let _ = fs::remove_dir_all(&root);
        assert_eq!(entries.len(), 2);
        assert_eq!(duplicate_count, 1);
        assert!(duplicate.record.status_message.contains("auth_index"));
        assert!(duplicate
            .record
            .status_message
            .contains("shared-auth-index"));
        assert!(duplicate.record.status_message.contains("首次文件"));
        assert!(duplicate
            .record
            .status_message
            .contains("不是因为重复选择目录"));
    }

    #[test]
    fn convert_skips_invalid_auth_files_without_failing_batch() {
        let root = std::env::temp_dir().join(format!(
            "sub2api-convert-invalid-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("good.json"),
            serde_json::to_string(&token_json("good@example.com", "acct-good")).unwrap(),
        )
        .unwrap();
        fs::write(root.join("sub2api.json"), r#"{"accounts":[]}"#).unwrap();

        let summary = inner_convert_to_sub2api(ConvertRequest {
            input_paths: vec![root.display().to_string()],
            json_contents: vec![],
            recursive: false,
            output_path: None,
            chunk_size: None,
            output_prefix: None,
            overwrite_existing: None,
        })
        .unwrap();

        let _ = fs::remove_dir_all(&root);
        assert_eq!(summary.accounts, 1);
        assert_eq!(summary.skipped_invalid, 1);
        assert_eq!(summary.issues.len(), 1);
        assert!(summary.json_text.unwrap().contains("good@example.com"));
    }

    #[test]
    fn convert_large_auth_directory_chunks_at_300_even_when_requested_larger() {
        let root =
            std::env::temp_dir().join(format!("sub2api-convert-large-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        for index in 0..610 {
            let email = format!("person{index}@example.com");
            let account_id = format!("acct-{index}");
            fs::write(
                root.join(format!("{index:04}.json")),
                serde_json::to_string(&token_json(&email, &account_id)).unwrap(),
            )
            .unwrap();
        }

        let output_prefix = root.join("out").join("sub2api-large");
        let preflight = inner_check_output_conflicts(&OutputConflictRequest {
            task: "convert_to_sub2api".into(),
            convert: Some(ConvertRequest {
                input_paths: vec![root.display().to_string()],
                json_contents: vec![],
                recursive: false,
                output_path: None,
                chunk_size: Some(500),
                output_prefix: Some(output_prefix.display().to_string()),
                overwrite_existing: None,
            }),
            reverse: None,
            split: None,
        })
        .unwrap();
        assert_eq!(preflight.accounts, Some(610));
        assert_eq!(preflight.estimated_parts, Some(3));

        let summary = inner_convert_to_sub2api(ConvertRequest {
            input_paths: vec![root.display().to_string()],
            json_contents: vec![],
            recursive: false,
            output_path: None,
            chunk_size: Some(500),
            output_prefix: Some(output_prefix.display().to_string()),
            overwrite_existing: None,
        })
        .unwrap();

        assert_eq!(summary.accounts, 610);
        assert_eq!(summary.part_files.len(), 3);
        assert!(summary.output_path.is_none());
        assert!(summary.json_text.is_none());
        for part in &summary.part_files {
            let data: Value = serde_json::from_str(&fs::read_to_string(part).unwrap()).unwrap();
            assert!(data["accounts"].as_array().unwrap().len() <= MAX_CHUNK_SIZE);
        }

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn convert_large_single_file_does_not_split_implicitly() {
        let root = std::env::temp_dir().join(format!(
            "sub2api-convert-single-large-test-{}",
            std::process::id()
        ));
        let input_dir = root.join("input");
        let output = root.join("single.json");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&input_dir).unwrap();
        for index in 0..301 {
            fs::write(
                input_dir.join(format!("{index:04}.json")),
                serde_json::to_string(&token_json(
                    &format!("single{index}@example.com"),
                    &format!("acct-single-{index}"),
                ))
                .unwrap(),
            )
            .unwrap();
        }

        let summary = inner_convert_to_sub2api(ConvertRequest {
            input_paths: vec![input_dir.display().to_string()],
            json_contents: vec![],
            recursive: false,
            output_path: Some(output.display().to_string()),
            chunk_size: None,
            output_prefix: None,
            overwrite_existing: None,
        })
        .unwrap();

        assert_eq!(summary.accounts, 301);
        assert_eq!(
            summary.output_path.as_deref(),
            Some(output.to_string_lossy().as_ref())
        );
        assert!(summary.part_files.is_empty());
        assert!(summary.json_text.is_none());
        assert!(output.exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn convert_page_json_rejects_more_than_memory_limit() {
        let json_contents = (0..=MAX_IN_MEMORY_CONVERT_ACCOUNTS)
            .map(|index| NamedJsonContent {
                name: format!("memory-{index}.json"),
                content: serde_json::to_string(&token_json(
                    &format!("memory{index}@example.com"),
                    &format!("acct-memory-{index}"),
                ))
                .unwrap(),
            })
            .collect();

        let error = inner_convert_to_sub2api(ConvertRequest {
            input_paths: vec![],
            json_contents,
            recursive: false,
            output_path: None,
            chunk_size: None,
            output_prefix: None,
            overwrite_existing: None,
        })
        .unwrap_err();

        assert!(error.to_string().contains("页面 JSON 最多支持"));
    }

    #[test]
    fn output_conflicts_detect_existing_convert_output_and_require_confirmation() {
        let root = std::env::temp_dir().join(format!(
            "sub2api-convert-conflict-test-{}",
            std::process::id()
        ));
        let input_dir = root.join("input");
        let output = root.join("out.json");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&input_dir).unwrap();
        fs::write(
            input_dir.join("good.json"),
            serde_json::to_string(&token_json("conflict@example.com", "acct-conflict")).unwrap(),
        )
        .unwrap();
        fs::write(&output, "{}").unwrap();

        let make_request = |overwrite_existing| ConvertRequest {
            input_paths: vec![input_dir.display().to_string()],
            json_contents: vec![],
            recursive: false,
            output_path: Some(output.display().to_string()),
            chunk_size: None,
            output_prefix: None,
            overwrite_existing,
        };

        let conflict_summary = inner_check_output_conflicts(&OutputConflictRequest {
            task: "convert_to_sub2api".into(),
            convert: Some(make_request(None)),
            reverse: None,
            split: None,
        })
        .unwrap();
        assert_eq!(conflict_summary.checked_paths, 1);
        assert_eq!(conflict_summary.accounts, Some(1));
        assert_eq!(conflict_summary.estimated_parts, None);
        assert_eq!(conflict_summary.source_files, Some(1));
        assert_eq!(conflict_summary.source_contents, Some(0));
        assert_eq!(conflict_summary.duplicates_skipped, Some(0));
        assert_eq!(conflict_summary.skipped_invalid, Some(0));
        assert_eq!(conflict_summary.conflicts.len(), 1);
        assert!(conflict_summary.conflicts[0].exists);

        let error = inner_convert_to_sub2api(make_request(None)).unwrap_err();
        assert!(error.to_string().contains("输出路径存在冲突"));

        let summary = inner_convert_to_sub2api(make_request(Some(true))).unwrap();
        assert_eq!(summary.accounts, 1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn output_conflicts_detect_existing_split_part() {
        let root = std::env::temp_dir().join(format!(
            "sub2api-split-conflict-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let input = root.join("accounts.json");
        let prefix = root.join("chunk");
        fs::write(
            &input,
            json!({
                "accounts": [
                    {"name": "a@example.com"},
                    {"name": "b@example.com"},
                    {"name": "c@example.com"}
                ],
                "proxies": []
            })
            .to_string(),
        )
        .unwrap();
        fs::write(root.join("chunk-part01.json"), "{}").unwrap();

        let make_request = |overwrite_existing| SplitRequest {
            input_path: Some(input.display().to_string()),
            json_content: None,
            chunk_size: 2,
            output_prefix: Some(prefix.display().to_string()),
            overwrite_existing,
        };
        let conflict_summary = inner_check_output_conflicts(&OutputConflictRequest {
            task: "split_sub2api".into(),
            convert: None,
            reverse: None,
            split: Some(make_request(None)),
        })
        .unwrap();
        assert_eq!(conflict_summary.checked_paths, 2);
        assert_eq!(conflict_summary.conflicts.len(), 1);
        assert!(conflict_summary.conflicts[0]
            .path
            .ends_with("chunk-part01.json"));

        let error = inner_split_sub2api(make_request(None)).unwrap_err();
        assert!(error.to_string().contains("输出路径存在冲突"));
        assert_eq!(
            inner_split_sub2api(make_request(Some(true)))
                .unwrap()
                .part_files
                .len(),
            2
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn output_conflicts_detect_reverse_export_batch_duplicates() {
        let root = std::env::temp_dir().join(format!(
            "sub2api-reverse-batch-conflict-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let input = json!({
            "accounts": [
                {"name": "same@example.com", "credentials": {"email": "same@example.com"}},
                {"name": "same@example.com", "credentials": {"email": "same@example.com"}},
                {"credentials": {"access_token": "missing-email"}}
            ]
        })
        .to_string();

        let conflict_summary = inner_check_output_conflicts(&OutputConflictRequest {
            task: "sub2api_to_cpa".into(),
            convert: None,
            reverse: Some(ReverseRequest {
                input_path: None,
                json_content: Some(input),
                output_dir: Some(root.display().to_string()),
                batch_size: None,
                task_id: None,
                overwrite_existing: None,
            }),
            split: None,
        })
        .unwrap();

        assert_eq!(conflict_summary.checked_paths, 2);
        assert_eq!(conflict_summary.accounts, Some(3));
        assert_eq!(conflict_summary.estimated_parts, None);
        assert_eq!(conflict_summary.source_files, Some(0));
        assert_eq!(conflict_summary.source_contents, Some(1));
        assert_eq!(conflict_summary.duplicates_skipped, Some(0));
        assert_eq!(conflict_summary.skipped_invalid, Some(1));
        assert_eq!(conflict_summary.conflicts.len(), 1);
        assert!(conflict_summary.conflicts[0].duplicate_in_batch);
        assert!(!conflict_summary.conflicts[0].exists);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reverse_export_groups_single_account_files_into_batch_directories() {
        let root = std::env::temp_dir().join(format!(
            "sub2api-reverse-batch-directory-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let accounts = (0..5)
            .map(|index| {
                json!({
                    "name": format!("user{index}@example.com"),
                    "credentials": {
                        "email": format!("user{index}@example.com"),
                        "access_token": format!("access-{index}"),
                        "refresh_token": format!("refresh-{index}")
                    }
                })
            })
            .collect::<Vec<_>>();

        let request = ReverseRequest {
            input_path: None,
            json_content: Some(json!({ "accounts": accounts }).to_string()),
            output_dir: Some(root.display().to_string()),
            batch_size: Some(2),
            task_id: None,
            overwrite_existing: None,
        };
        let preflight = inner_check_output_conflicts(&OutputConflictRequest {
            task: "sub2api_to_cpa".into(),
            convert: None,
            reverse: Some(request.clone()),
            split: None,
        })
        .unwrap();
        assert_eq!(preflight.accounts, Some(5));
        assert_eq!(preflight.estimated_parts, Some(3));

        let summary = inner_sub2api_to_cpa(request).unwrap();

        assert_eq!(summary.accounts, 5);
        assert_eq!(summary.written, 5);
        assert_eq!(summary.batch_size, Some(2));
        assert_eq!(summary.batches, 3);
        assert_eq!(summary.batch_directories.len(), 3);
        assert!(root
            .join("batch-001")
            .join("user0@example.com.json")
            .exists());
        assert!(root
            .join("batch-002")
            .join("user2@example.com.json")
            .exists());
        assert!(root
            .join("batch-003")
            .join("user4@example.com.json")
            .exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn preview_sub2api_counts_accounts_from_file_without_writing() {
        let root =
            std::env::temp_dir().join(format!("sub2api-preview-file-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let input = root.join("accounts.json");
        fs::write(
            &input,
            json!({
                "accounts": [
                    {"name": "a@example.com"},
                    {"name": "b@example.com"},
                    {"name": "c@example.com"}
                ],
                "proxies": []
            })
            .to_string(),
        )
        .unwrap();

        let summary = inner_preview_sub2api(PreviewSub2apiRequest {
            input_path: Some(input.display().to_string()),
            json_content: None,
            chunk_size: 2,
            output_prefix: Some(root.join("part").display().to_string()),
        });

        let _ = fs::remove_dir_all(&root);
        assert_eq!(summary.source, "file");
        assert_eq!(summary.accounts, 3);
        assert_eq!(summary.chunk_size, 2);
        assert_eq!(summary.estimated_parts, 2);
        assert!(summary.issues.is_empty());
    }

    #[test]
    fn preview_sub2api_reports_inline_json_errors_without_failing_command() {
        let summary = inner_preview_sub2api(PreviewSub2apiRequest {
            input_path: None,
            json_content: Some("{not-json".into()),
            chunk_size: 50,
            output_prefix: None,
        });

        assert_eq!(summary.source, "inline");
        assert_eq!(summary.accounts, 0);
        assert_eq!(summary.estimated_parts, 0);
        assert!(summary
            .issues
            .iter()
            .any(|issue| issue.contains("JSON 解析失败")));
    }

    #[test]
    fn preview_sub2api_validates_empty_accounts_and_chunk_size() {
        let summary = inner_preview_sub2api(PreviewSub2apiRequest {
            input_path: None,
            json_content: Some(r#"{"accounts":[]}"#.into()),
            chunk_size: 0,
            output_prefix: None,
        });

        assert_eq!(summary.source, "inline");
        assert_eq!(summary.accounts, 0);
        assert_eq!(summary.chunk_size, DEFAULT_CHUNK_SIZE);
        assert!(summary
            .issues
            .iter()
            .any(|issue| issue.contains("每片账号数必须大于 0")));
        assert!(summary
            .issues
            .iter()
            .any(|issue| issue.contains("accounts 数组为空")));
    }

    #[test]
    fn preview_sub2api_clamps_chunk_size_to_maximum() {
        let summary = inner_preview_sub2api(PreviewSub2apiRequest {
            input_path: None,
            json_content: Some(
                json!({
                    "accounts": (0..610).map(|index| json!({"name": format!("u{index}@example.com")})).collect::<Vec<_>>()
                })
                .to_string(),
            ),
            chunk_size: 500,
            output_prefix: None,
        });

        assert_eq!(summary.accounts, 610);
        assert_eq!(summary.chunk_size, MAX_CHUNK_SIZE);
        assert_eq!(summary.estimated_parts, 3);
        assert!(summary
            .issues
            .iter()
            .any(|issue| issue.contains("每片账号数最大")));
    }

    #[test]
    fn trash_move_moves_json_without_deleting_content() {
        let root = std::env::temp_dir().join(format!("sub2api-trash-test-{}", std::process::id()));
        let trash = root.join("废纸箱");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let source = root.join("auth.json");
        fs::write(
            &source,
            serde_json::to_string(&token_json("trash@example.com", "acct-trash")).unwrap(),
        )
        .unwrap();

        let summary = inner_move_auth_files_to_trash(TrashMoveRequest {
            paths: vec![source.display().to_string()],
            trash_dir: trash.display().to_string(),
        })
        .unwrap();

        let destination = PathBuf::from(summary.results[0].destination.as_ref().unwrap());
        assert_eq!(summary.moved, 1);
        assert!(!source.exists());
        assert!(destination.exists());
        assert!(destination.starts_with(&trash));

        let _ = fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn inspection_refreshes_after_expired_usage_401() {
        let id_token = fake_jwt(json!({
            "email": "person@example.com",
            AUTH_CLAIM_KEY: {
                "chatgpt_account_id": "acct-1"
            }
        }));
        let base_url = start_mock_http_server(vec![
            http_json_response(
                401,
                r#"{"message":"Provided authentication token is expired. Please try signing in again."}"#,
            ),
            http_json_response(
                200,
                &json!({
                    "access_token": "new-access-token",
                    "refresh_token": "new-refresh-token",
                    "id_token": id_token,
                    "token_type": "Bearer",
                    "expires_in": 3600
                })
                .to_string(),
            ),
            http_json_response(
                200,
                r#"{"rate_limit":{"primary_window":{"used_percent":25,"reset_at":"2026-07-06T00:00:00Z"},"secondary_window":{"used_percent":10,"reset_at":"2026-07-13T00:00:00Z"}}}"#,
            ),
        ]);
        let mut value = token_json("person@example.com", "acct-1");
        value["refresh_token"] = json!("refresh-token");
        let token = parse_token_json(
            &serde_json::to_string(&value).unwrap(),
            "auth.json",
            Utc.timestamp_opt(0, 0).single().unwrap(),
        )
        .unwrap();
        let client = Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();

        let result = inspect_one_account_with_urls(
            &client,
            token,
            100.0,
            &format!("{base_url}/usage"),
            &format!("{base_url}/oauth/token"),
        )
        .await;

        assert_eq!(result.group, "available");
        assert_eq!(result.status_code, Some(200));
        assert_eq!(result.refresh_status.as_deref(), Some("success"));
        assert_eq!(result.refresh_message.as_deref(), Some("本次临时刷新成功"));
        assert_eq!(result.used_percent, Some(25.0));
    }

    #[tokio::test]
    async fn inspection_uses_usage_plan_type_over_local_metadata() {
        let base_url = start_mock_http_server(vec![http_json_response(
            200,
            r#"{"plan_type":"team","rate_limit":{"primary_window":{"used_percent":25,"reset_at":"2026-07-06T00:00:00Z"},"secondary_window":{"used_percent":10,"reset_at":"2026-07-13T00:00:00Z"}}}"#,
        )]);
        let mut value = token_json_without_plan("usage-plan@example.com", "acct-usage-plan");
        value["plan_type"] = json!("k12");
        let token = parse_token_json(
            &serde_json::to_string(&value).unwrap(),
            "usage-plan.json",
            Utc.timestamp_opt(0, 0).single().unwrap(),
        )
        .unwrap();
        let client = Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();

        let result = inspect_one_account_with_urls(
            &client,
            token,
            100.0,
            &format!("{base_url}/usage"),
            &format!("{base_url}/oauth/token"),
        )
        .await;

        assert_eq!(result.group, "available");
        assert_eq!(result.plan_type.as_deref(), Some("team"));
        assert_eq!(result.account_type.as_deref(), Some("team"));
    }

    #[tokio::test]
    async fn inspection_marks_reauth_when_refresh_fails() {
        let base_url = start_mock_http_server(vec![
            http_json_response(
                401,
                r#"{"message":"Your authentication token has been invalidated. Please try signing in again."}"#,
            ),
            http_json_response(
                400,
                r#"{"error":"invalid_grant","code":"refresh_token_reused"}"#,
            ),
        ]);
        let mut value = token_json("person@example.com", "acct-1");
        value["refresh_token"] = json!("refresh-token");
        let token = parse_token_json(
            &serde_json::to_string(&value).unwrap(),
            "auth.json",
            Utc.timestamp_opt(0, 0).single().unwrap(),
        )
        .unwrap();
        let client = Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();

        let result = inspect_one_account_with_urls(
            &client,
            token,
            100.0,
            &format!("{base_url}/usage"),
            &format!("{base_url}/oauth/token"),
        )
        .await;

        assert_eq!(result.group, "invalidated");
        assert_eq!(result.status_code, Some(401));
        assert_eq!(result.refresh_status.as_deref(), Some("failed"));
        assert_eq!(result.error_code.as_deref(), Some("token_invalidated"));
        assert_eq!(result.error_type.as_deref(), Some("refresh_failed"));
        assert!(result
            .raw_response
            .as_deref()
            .unwrap_or_default()
            .contains("invalidated"));
        assert!(result.reason.contains("刷新失败，需重新登录"));
    }

    #[test]
    fn classify_codex_exposes_specific_upstream_diagnostics() {
        let invalidated_body = json!({
            "error": {
                "type": "authentication_error",
                "message": "Your authentication token has been invalidated. Please try signing in again."
            }
        });
        let invalidated_text = invalidated_body.to_string();
        let invalidated = classify_codex(401, &invalidated_body, &invalidated_text, 100.0);
        assert_eq!(invalidated.group, "invalidated");
        assert_eq!(
            invalidated.reason,
            "接口返回 401，认证令牌已失效，建议重新登录账号"
        );
        assert_eq!(
            invalidated.diagnostic.error_type.as_deref(),
            Some("authentication_error")
        );
        assert_eq!(
            invalidated.diagnostic.error_code.as_deref(),
            Some("token_invalidated")
        );
        assert!(invalidated
            .diagnostic
            .raw_response
            .as_deref()
            .unwrap_or_default()
            .contains("invalidated"));

        let expired_body = json!({
            "message": "Provided authentication token is expired. Please try signing in again."
        });
        let expired_text = expired_body.to_string();
        let expired = classify_codex(401, &expired_body, &expired_text, 100.0);
        assert_eq!(expired.group, "expired");
        assert_eq!(expired.reason, "接口返回 401，登录已过期，建议重新登录账号");
        assert_eq!(
            expired.diagnostic.error_code.as_deref(),
            Some("token_expired")
        );

        let deactivated_body = json!({
            "error": {
                "code": "deactivated_workspace",
                "message": "Workspace is deactivated"
            }
        });
        let deactivated_text = deactivated_body.to_string();
        let deactivated = classify_codex(402, &deactivated_body, &deactivated_text, 100.0);
        assert_eq!(deactivated.group, "deactivated");
        assert_eq!(
            deactivated.reason,
            "接口返回 402，工作区已停用，建议删除账号"
        );
        assert_eq!(
            deactivated.diagnostic.error_code.as_deref(),
            Some("deactivated_workspace")
        );

        let quota_body = json!({
            "error": {
                "code": "payment_required",
                "message": "limit reached"
            }
        });
        let quota_text = quota_body.to_string();
        let quota = classify_codex(402, &quota_body, &quota_text, 100.0);
        assert_eq!(quota.group, "exhausted");
        assert_eq!(quota.reason, "接口返回 HTTP 402，额度已耗尽，建议禁用账号");
        assert_eq!(
            quota.diagnostic.error_code.as_deref(),
            Some("payment_required")
        );

        let rate_limit_body = json!({
            "error": {
                "code": "usage_limit_reached",
                "message": "rate limit reached"
            }
        });
        let rate_limit_text = rate_limit_body.to_string();
        let rate_limit = classify_codex(429, &rate_limit_body, &rate_limit_text, 100.0);
        assert_eq!(rate_limit.group, "exhausted");
        assert_eq!(
            rate_limit.reason,
            "接口返回 429，用量或频率达到限制，建议禁用账号"
        );
        assert_eq!(
            rate_limit.diagnostic.error_code.as_deref(),
            Some("usage_limit_reached")
        );

        let fallback_body = json!({
            "error": {
                "type": "server_error",
                "message": "bad gateway"
            }
        });
        let fallback_text = fallback_body.to_string();
        let fallback = classify_codex(503, &fallback_body, &fallback_text, 100.0);
        assert_eq!(fallback.group, "error");
        assert_eq!(fallback.reason, "接口返回 HTTP 503，建议查看原始响应");
        assert_eq!(
            fallback.diagnostic.error_type.as_deref(),
            Some("server_error")
        );
        assert_eq!(fallback.diagnostic.error_code.as_deref(), Some("http_503"));
    }

    #[test]
    fn classify_codex_keeps_short_window_threshold_when_weekly_available() {
        let short_window_body = json!({
            "rate_limit": {
                "allowed": false,
                "limit_reached": true,
                "primary_window": {
                    "used_percent": 100,
                    "reset_at": "2026-07-07T05:49:00Z"
                },
                "secondary_window": {
                    "used_percent": 17,
                    "reset_at": "2026-07-14T00:49:00Z"
                }
            }
        });
        let short_window_text = short_window_body.to_string();
        let short_window = classify_codex(200, &short_window_body, &short_window_text, 100.0);

        assert_eq!(short_window.group, "available");
        assert_eq!(
            short_window.reason,
            "5 小时额度达到阈值，但周额度仍可用，暂不禁用账号"
        );
        assert_eq!(short_window.used_percent, Some(100.0));
        assert_eq!(short_window.usage.primary_used_percent, Some(100.0));
        assert_eq!(short_window.usage.secondary_used_percent, Some(17.0));

        let weekly_body = json!({
            "rate_limit": {
                "primary_window": {
                    "used_percent": 18
                },
                "secondary_window": {
                    "used_percent": 100
                }
            }
        });
        let weekly_text = weekly_body.to_string();
        let weekly = classify_codex(200, &weekly_body, &weekly_text, 100.0);

        assert_eq!(weekly.group, "exhausted");
        assert_eq!(weekly.reason, "周额度达到阈值，建议禁用账号");
        assert_eq!(weekly.usage.secondary_used_percent, Some(100.0));
    }

    fn start_mock_http_server(responses: Vec<String>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        thread::spawn(move || {
            for response in responses {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut buffer = [0_u8; 8192];
                let _ = std::io::Read::read(&mut stream, &mut buffer);
                let _ = std::io::Write::write_all(&mut stream, response.as_bytes());
            }
        });
        format!("http://{address}")
    }

    fn http_json_response(status_code: u16, body: &str) -> String {
        let status_text = match status_code {
            200 => "OK",
            400 => "Bad Request",
            401 => "Unauthorized",
            _ => "OK",
        };
        format!(
            "HTTP/1.1 {status_code} {status_text}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            load_auth_directory,
            move_auth_files_to_trash,
            convert_to_sub2api,
            check_output_conflicts,
            sub2api_to_cpa,
            split_sub2api,
            preview_sub2api,
            inspect_codex_accounts,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

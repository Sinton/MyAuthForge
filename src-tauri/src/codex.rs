use crate::auth::{
    invalid_inline_auth_record, is_codex_provider, mark_invalid_record, parse_token_json,
    result_from_record, result_from_record_with_usage_and_refresh, ParsedToken,
};
use crate::auth_registry::{
    apply_duplicate_marker, load_group_for_record, parse_auth_registry_entries_chunk,
};
use crate::codex_classifier::{
    classify_codex, infer_error_code, merge_refresh_failure_diagnostic, normalize_raw_response,
    short_error_detail,
};
use crate::events::{
    auth_registry_batch_size, emit_inspect_result_batch, emit_task_progress,
    inspect_result_batch_size, task_id_or_default, INSPECT_PROGRESS_EVENT,
};
use crate::filesystem::collect_json_files;
use crate::token_utils::{decode_jwt_payload, int_field, str_field};
use crate::{
    AuthFileRecord, InspectRequest, InspectResult, InspectResultBatchEvent, InspectSummary,
    TaskProgressEvent, ACCESS_TOKEN_REFRESH_LEEWAY_SECS, AUTH_CLAIM_KEY, CODEX_CLIENT_ID,
    CODEX_TOKEN_URL, CODEX_USAGE_URL,
};
use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use futures::stream::{self, StreamExt};
use reqwest::{Client, Proxy};
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;
use tauri::AppHandle;

#[derive(Debug, Clone)]
pub(crate) struct RefreshedCodexToken {
    pub(crate) access_token: String,
    pub(crate) refresh_token: String,
    pub(crate) id_token: String,
    pub(crate) token_type: String,
    pub(crate) account_id: String,
    pub(crate) email: String,
    pub(crate) expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub(crate) struct UsageProbeResponse {
    pub(crate) status_code: u16,
    pub(crate) body_text: String,
    pub(crate) body_json: Value,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct UsageWindows {
    pub(crate) primary_used_percent: Option<f64>,
    pub(crate) primary_reset_at: Option<String>,
    pub(crate) secondary_used_percent: Option<f64>,
    pub(crate) secondary_reset_at: Option<String>,
    pub(crate) plan_type: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct CodexClassification {
    pub(crate) group: String,
    pub(crate) used_percent: Option<f64>,
    pub(crate) reason: String,
    pub(crate) usage: UsageWindows,
    pub(crate) diagnostic: DiagnosticInfo,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct DiagnosticInfo {
    pub(crate) error_type: Option<String>,
    pub(crate) error_code: Option<String>,
    pub(crate) message: Option<String>,
    pub(crate) raw_response: Option<String>,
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

    pub(crate) fn from_upstream(status_code: u16, body_json: &Value, body_text: &str) -> Self {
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

pub(crate) async fn inner_inspect_codex_accounts(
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

pub(crate) async fn inspect_one_account_with_urls(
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

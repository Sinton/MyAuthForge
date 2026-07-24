use crate::codex::{DiagnosticInfo, UsageWindows};
use crate::filesystem::{email_hint_from_path, path_label, token_email_hint};
use crate::token_utils::{
    bool_field, decode_jwt_payload, int_field, non_empty, parse_expiry_time,
    resolve_codex_plan_type, str_field, string_or_join_array,
};
use crate::{AuthFileRecord, InspectResult, AUTH_CLAIM_KEY};
use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, TimeZone, Utc};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

#[derive(Debug, Clone)]
pub(crate) struct ParsedToken {
    pub(crate) account: Value,
    pub(crate) email: String,
    pub(crate) access_token: String,
    pub(crate) refresh_token: String,
    pub(crate) id_token: String,
    pub(crate) token_type: String,
    pub(crate) expires_at: Option<DateTime<Utc>>,
    pub(crate) account_id: String,
    pub(crate) auth_file: AuthFileRecord,
}

pub(crate) fn parse_source_files_for_sub2api(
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

pub(crate) fn parse_token_json_for_sub2api(
    content: &str,
    source_name: &str,
    now: DateTime<Utc>,
) -> Result<ParsedToken> {
    parse_token_json_inner(content, source_name, now, false)
}

pub(crate) fn parse_token_json(
    content: &str,
    source_name: &str,
    now: DateTime<Utc>,
) -> Result<ParsedToken> {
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

pub(crate) fn auth_record_from_value(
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

pub(crate) fn invalid_auth_record(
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

pub(crate) fn invalid_inline_auth_record(name: &str, message: String) -> AuthFileRecord {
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

pub(crate) fn mark_invalid_record(mut record: AuthFileRecord, message: String) -> AuthFileRecord {
    record.status = "invalid".into();
    record.status_message = message;
    record.unavailable = true;
    record
}

pub(crate) fn result_from_record(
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

pub(crate) fn result_from_record_with_usage(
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

pub(crate) fn result_from_record_with_usage_and_refresh(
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

pub(crate) fn file_info(path: &Path) -> (u64, String) {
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

pub(crate) fn duplicate_key(record: &AuthFileRecord) -> String {
    non_empty(record.auth_index.clone())
        .map_or_else(String::new, |value| format!("auth_index:{}", value.trim()))
}

pub(crate) fn duplicate_status_message(duplicate_key: &str, first_source: &str) -> String {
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

pub(crate) fn is_codex_provider(provider: &str) -> bool {
    matches!(provider, "codex" | "openai")
}

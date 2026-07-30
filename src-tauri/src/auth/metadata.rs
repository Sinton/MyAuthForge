use super::{provider::resolve_provider, resolve_codex_plan_type};
use crate::filesystem::{email_hint_from_path, path_label, token_email_hint};
use crate::token_utils::{
    bool_field, decode_jwt_payload, int_field, non_empty, parse_expiry_time, str_field,
};
use crate::{AuthFileRecord, AUTH_CLAIM_KEY};
use chrono::{DateTime, TimeZone, Utc};
use serde_json::Value;
use std::fs;
use std::path::Path;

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

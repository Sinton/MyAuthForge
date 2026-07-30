use super::{auth_record_from_value, file_info, is_codex_provider, resolve_codex_plan_type};
use crate::filesystem::email_hint_from_path;
use crate::token_utils::{
    decode_jwt_payload, int_field, non_empty, parse_expiry_time, str_field, string_or_join_array,
};
use crate::{AuthFileRecord, DomainError, AUTH_CLAIM_KEY};
use anyhow::{Context, Result};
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
    let value: Value = serde_json::from_str(content).map_err(|error| {
        DomainError::validation("invalid_auth_json", format!("JSON 解析失败: {source_name}"))
            .with_source(error)
    })?;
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
        return Err(
            DomainError::validation("invalid_auth_file", auth_file.status_message.clone()).into(),
        );
    }
    if strict_inspection && auth_file.status == "disabled" {
        return Err(DomainError::validation("auth_file_disabled", "认证文件已禁用").into());
    }
    if strict_inspection && auth_file.status == "expired" && refresh_token.is_empty() {
        return Err(DomainError::validation(
            "auth_metadata_expired",
            "认证元数据已过期，且缺少 refresh_token",
        )
        .into());
    }
    if !is_codex_provider(&auth_file.provider) {
        return Err(DomainError::validation(
            "unsupported_auth_provider",
            format!("不支持的 provider: {}", auth_file.provider),
        )
        .into());
    }
    if strict_inspection && access_token.is_empty() && refresh_token.is_empty() {
        return Err(DomainError::validation(
            "missing_inspection_token",
            format!("缺少 access_token/refresh_token/rt: {source_name}"),
        )
        .into());
    }
    if !strict_inspection
        && access_token.is_empty()
        && refresh_token.is_empty()
        && id_token.is_empty()
    {
        return Err(DomainError::validation(
            "missing_conversion_token",
            format!("缺少 access_token/refresh_token/rt/id_token: {source_name}"),
        )
        .into());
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
        .ok_or_else(|| {
            DomainError::validation("missing_auth_email", format!("缺少 email: {source_name}"))
        })?;
    let account_id = if strict_inspection && refresh_token.is_empty() {
        non_empty(auth_file.account_id.clone())
            .or_else(|| str_field(&value, "account_id"))
            .or_else(|| str_field(&value, "chatgpt_account_id"))
            .or_else(|| str_field(auth_claims, "chatgpt_account_id"))
            .ok_or_else(|| {
                DomainError::validation(
                    "missing_chatgpt_account_id",
                    format!("缺少 account_id/chatgpt_account_id: {source_name}"),
                )
            })?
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

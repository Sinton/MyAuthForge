use super::{CodexClassification, DiagnosticInfo, UsageWindows};
use crate::auth::{result_from_record_with_details, InspectResultDetails, ParsedToken};
use crate::codex_classifier::{
    classify_codex, merge_refresh_failure_diagnostic, short_error_detail,
};
use crate::token_utils::{decode_jwt_payload, int_field, str_field};
use crate::{
    DomainError, InspectResult, ACCESS_TOKEN_REFRESH_LEEWAY_SECS, AUTH_CLAIM_KEY, CODEX_CLIENT_ID,
    CODEX_TOKEN_URL, CODEX_USAGE_URL,
};
use anyhow::Result;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use reqwest::Client;
use serde_json::Value;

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

pub(super) async fn inspect_one_account(
    client: &Client,
    token: ParsedToken,
    threshold: f64,
) -> InspectResult {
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
    let mut refreshed = false;

    if should_refresh_before_usage(&token) {
        match refresh_token_for_inspection(client, token_url, &mut token).await {
            Ok(message) => {
                refreshed = true;
                refresh_status = Some("success".into());
                refresh_message = Some(message);
            }
            Err(error) => {
                return result_from_record_with_details(
                    token.auth_file,
                    InspectResultDetails {
                        group: "invalidated".into(),
                        used_percent: None,
                        reason: format!(
                            "刷新失败，需重新登录：{}",
                            short_error_detail(&error.to_string())
                        ),
                        status_code: None,
                        usage: UsageWindows::default(),
                        refresh_status: Some("failed".into()),
                        refresh_message: Some("刷新失败，需重新登录".into()),
                        diagnostic: DiagnosticInfo::from_local_error(
                            "refresh_failed",
                            &error.to_string(),
                        ),
                    },
                );
            }
        }
    }

    let first_probe = request_codex_usage(client, usage_url, &token).await;
    let first_probe = match first_probe {
        Ok(probe) => probe,
        Err(error) => {
            return result_from_record_with_details(
                token.auth_file,
                InspectResultDetails {
                    group: "error".into(),
                    used_percent: None,
                    reason: error.to_string(),
                    status_code: None,
                    usage: UsageWindows::default(),
                    refresh_status,
                    refresh_message,
                    diagnostic: DiagnosticInfo::from_local_error(
                        "network_error",
                        &error.to_string(),
                    ),
                },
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
                return result_from_record_with_details(
                    token.auth_file,
                    InspectResultDetails {
                        group: first_classification.group,
                        used_percent: first_classification.used_percent,
                        reason: format!(
                            "刷新失败，需重新登录：{}",
                            short_error_detail(&error.to_string())
                        ),
                        status_code: Some(first_probe.status_code),
                        usage: first_classification.usage,
                        refresh_status: Some("failed".into()),
                        refresh_message: Some("刷新失败，需重新登录".into()),
                        diagnostic: merge_refresh_failure_diagnostic(
                            first_classification.diagnostic,
                            &error.to_string(),
                        ),
                    },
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
                return result_from_record_with_details(
                    token.auth_file,
                    InspectResultDetails {
                        group: second_classification.group,
                        used_percent: second_classification.used_percent,
                        reason: second_classification.reason,
                        status_code: Some(second_probe.status_code),
                        usage: second_classification.usage,
                        refresh_status,
                        refresh_message,
                        diagnostic: second_classification.diagnostic,
                    },
                );
            }
            Err(error) => {
                return result_from_record_with_details(
                    token.auth_file,
                    InspectResultDetails {
                        group: "error".into(),
                        used_percent: None,
                        reason: error.to_string(),
                        status_code: None,
                        usage: UsageWindows::default(),
                        refresh_status,
                        refresh_message,
                        diagnostic: DiagnosticInfo::from_local_error(
                            "network_error",
                            &error.to_string(),
                        ),
                    },
                );
            }
        }
    }

    result_from_record_with_details(
        token.auth_file,
        InspectResultDetails {
            group: first_classification.group,
            used_percent: first_classification.used_percent,
            reason: first_classification.reason,
            status_code: Some(first_probe.status_code),
            usage: first_classification.usage,
            refresh_status,
            refresh_message,
            diagnostic: first_classification.diagnostic,
        },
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
        return Err(DomainError::validation(
            "missing_usage_access_token",
            "缺少 access_token，无法请求 usage",
        )
        .into());
    }
    if token.account_id.trim().is_empty() {
        return Err(DomainError::validation(
            "missing_usage_account_id",
            "缺少 account_id/chatgpt_account_id，无法请求 usage",
        )
        .into());
    }

    let response = client
        .get(usage_url)
        .header("Content-Type", "application/json")
        .bearer_auth(&token.access_token)
        .header("Chatgpt-Account-Id", &token.account_id)
        .send()
        .await
        .map_err(|error| {
            DomainError::network("usage_request_failed", "usage 请求失败").with_source(error)
        })?;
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
        return Err(DomainError::validation("missing_refresh_token", "缺少 refresh_token").into());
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
        .map_err(|error| {
            DomainError::network("token_refresh_request_failed", "token refresh 请求失败")
                .with_source(error)
        })?;
    let status_code = response.status().as_u16();
    let body_text = response.text().await.unwrap_or_default();
    if !(200..300).contains(&status_code) {
        return Err(DomainError::validation(
            "token_refresh_rejected",
            format!(
                "token refresh HTTP {status_code}: {}",
                short_error_detail(&body_text)
            ),
        )
        .into());
    }
    let body_json: Value = serde_json::from_str(&body_text).map_err(|error| {
        DomainError::internal(
            "invalid_token_refresh_response",
            "token refresh 响应 JSON 解析失败",
        )
        .with_source(error)
    })?;
    let access_token = str_field(&body_json, "access_token").ok_or_else(|| {
        DomainError::internal(
            "token_refresh_access_token_missing",
            "token refresh 响应缺少 access_token",
        )
    })?;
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

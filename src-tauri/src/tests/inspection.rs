use super::*;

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
    value["expired"] = json!("2099-01-01T00:00:00Z");
    let token = parse_token_json(
        &serde_json::to_string(&value).unwrap(),
        "auth.json",
        Utc.timestamp_opt(0, 0).single().unwrap(),
    )
    .unwrap();
    let client = Client::builder()
        .timeout(Duration::from_secs(5))
        .no_proxy()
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

    assert_eq!(result.group, "available", "{result:#?}");
    assert_eq!(result.status_code, Some(200));
    assert_eq!(result.refresh_status.as_deref(), Some("success"));
    assert_eq!(result.refresh_message.as_deref(), Some("本次临时刷新成功"));
    assert_eq!(result.used_percent, Some(25.0));
}
#[tokio::test]
async fn inspection_does_not_refresh_twice_after_preflight_refresh() {
    let id_token = fake_jwt(json!({
        "email": "preflight@example.com",
        AUTH_CLAIM_KEY: {
            "chatgpt_account_id": "acct-preflight"
        }
    }));
    let base_url = start_mock_http_server(vec![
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
            401,
            r#"{"message":"Your authentication token has been invalidated. Please try signing in again."}"#,
        ),
    ]);
    let mut value = token_json("preflight@example.com", "acct-preflight");
    value["refresh_token"] = json!("refresh-token");
    value["expired"] = json!("2000-01-01T00:00:00Z");
    let token = parse_token_json(
        &serde_json::to_string(&value).unwrap(),
        "preflight.json",
        Utc.timestamp_opt(0, 0).single().unwrap(),
    )
    .unwrap();
    let client = Client::builder()
        .timeout(Duration::from_secs(5))
        .no_proxy()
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

    assert_eq!(result.group, "invalidated", "{result:#?}");
    assert_eq!(result.status_code, Some(401));
    assert_eq!(result.refresh_status.as_deref(), Some("success"));
    assert_eq!(result.error_code.as_deref(), Some("token_invalidated"));
}

#[tokio::test]
async fn inspection_uses_usage_plan_type_over_local_metadata() {
    let base_url = start_mock_http_server(vec![http_json_response(
        200,
        r#"{"plan_type":"team","rate_limit":{"primary_window":{"used_percent":25,"reset_at":"2026-07-06T00:00:00Z"},"secondary_window":{"used_percent":10,"reset_at":"2026-07-13T00:00:00Z"}}}"#,
    )]);
    let mut value = token_json_without_plan("usage-plan@example.com", "acct-usage-plan");
    value["plan_type"] = json!("k12");
    value["expired"] = json!("2099-01-01T00:00:00Z");
    let token = parse_token_json(
        &serde_json::to_string(&value).unwrap(),
        "usage-plan.json",
        Utc.timestamp_opt(0, 0).single().unwrap(),
    )
    .unwrap();
    let client = Client::builder()
        .timeout(Duration::from_secs(5))
        .no_proxy()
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

    assert_eq!(result.group, "available", "{result:#?}");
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
    value["expired"] = json!("2099-01-01T00:00:00Z");
    let token = parse_token_json(
        &serde_json::to_string(&value).unwrap(),
        "auth.json",
        Utc.timestamp_opt(0, 0).single().unwrap(),
    )
    .unwrap();
    let client = Client::builder()
        .timeout(Duration::from_secs(5))
        .no_proxy()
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

    assert_eq!(result.group, "invalidated", "{result:#?}");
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

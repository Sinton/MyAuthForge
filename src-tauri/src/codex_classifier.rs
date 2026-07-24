use crate::codex::{CodexClassification, DiagnosticInfo, UsageWindows};
use crate::token_utils::{bool_field, number_field, reset_time_field, resolve_usage_plan_type};
use serde_json::Value;

pub(crate) fn short_error_detail(value: &str) -> String {
    let normalized = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.chars().count() <= 180 {
        return normalized;
    }
    normalized.chars().take(180).collect::<String>() + "..."
}

pub(crate) fn merge_refresh_failure_diagnostic(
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

pub(crate) fn infer_error_code(status_code: u16, body_text: &str) -> Option<String> {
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

pub(crate) fn normalize_raw_response(body_json: &Value, body_text: &str) -> Option<String> {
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

pub(crate) fn classify_codex(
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

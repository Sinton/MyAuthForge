use crate::DomainError;
use anyhow::Result;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, TimeZone, Utc};
use serde_json::Value;

pub(crate) fn decode_jwt_payload(token: &str) -> Result<Value> {
    let payload = token
        .split('.')
        .nth(1)
        .ok_or_else(|| DomainError::validation("invalid_jwt", "JWT 格式非法"))?;
    let decoded = URL_SAFE_NO_PAD.decode(payload).map_err(|error| {
        DomainError::validation("invalid_jwt_payload", "JWT payload 不是有效的 Base64URL")
            .with_source(error)
    })?;
    serde_json::from_slice(&decoded).map_err(|error| {
        DomainError::validation("invalid_jwt_claims", "JWT payload 不是有效 JSON")
            .with_source(error)
            .into()
    })
}

pub(crate) fn parse_expiry_time(value: &str) -> Result<DateTime<Utc>> {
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
    Err(DomainError::validation(
        "unsupported_time_format",
        format!("不支持的时间格式: {value}"),
    )
    .into())
}

pub(crate) fn non_empty(value: String) -> Option<String> {
    if value.trim().is_empty() {
        None
    } else {
        Some(value)
    }
}

pub(crate) fn str_field(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(|value| match value {
        Value::String(text) => Some(text.to_string()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    })
}

pub(crate) fn int_field(value: &Value, key: &str) -> Option<i64> {
    value.get(key).and_then(|value| match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    })
}

pub(crate) fn number_field(value: &Value, key: &str) -> Option<f64> {
    value.get(key).and_then(|value| match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    })
}

pub(crate) fn reset_time_field(value: &Value) -> Option<String> {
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

pub(crate) fn string_time_field(value: &Value, key: &str) -> Option<String> {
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

pub(crate) fn bool_field(value: &Value, key: &str) -> Option<bool> {
    value.get(key).and_then(|value| match value {
        Value::Bool(flag) => Some(*flag),
        Value::String(text) => text.parse().ok(),
        _ => None,
    })
}

pub(crate) fn string_or_join_array(value: Option<&Value>) -> Option<String> {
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

use crate::codex_classifier::{infer_error_code, normalize_raw_response, short_error_detail};
use crate::token_utils::str_field;
use serde_json::Value;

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
    pub(crate) fn from_local_error(error_code: &str, message: &str) -> Self {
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

use crate::token_utils::str_field;
use serde_json::Value;

pub(super) fn resolve_provider(
    value: &Value,
    access_token: &str,
    id_token: &str,
    account_id: &str,
) -> String {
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

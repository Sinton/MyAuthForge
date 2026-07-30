use crate::token_utils::{decode_jwt_payload, str_field};
use crate::AUTH_CLAIM_KEY;
use serde_json::Value;

pub(crate) fn clean_codex_plan_type(value: Option<String>) -> Option<String> {
    let text = value?.trim().to_string();
    if text.is_empty() {
        return None;
    }
    let normalized = text.to_ascii_lowercase();
    if matches!(
        normalized.as_str(),
        "codex" | "openai" | "oauth" | "unknown" | "bearer"
    ) {
        return None;
    }
    Some(match normalized.as_str() {
        "k12" | "team" | "plus" | "free" | "pro" | "prolite" | "pro-lite" | "pro_lite" => {
            normalized
        }
        _ => text,
    })
}

fn plan_type_from_object(value: &Value) -> Option<String> {
    clean_codex_plan_type(
        str_field(value, "plan_type")
            .or_else(|| str_field(value, "planType"))
            .or_else(|| str_field(value, "account_type"))
            .or_else(|| str_field(value, "accountType")),
    )
}

fn plan_type_from_id_token(value: Option<&Value>) -> Option<String> {
    let value = value?;
    if value.is_object() {
        return plan_type_from_object(value);
    }
    let token = value.as_str()?;
    let claims = decode_jwt_payload(token).ok()?;
    plan_type_from_object(&claims)
}

fn auth_claim_plan_type(value: &Value) -> Option<String> {
    clean_codex_plan_type(str_field(value, "chatgpt_plan_type"))
}

fn nested_object<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get(key).filter(|value| value.is_object())
}

pub(crate) fn resolve_codex_plan_type(
    value: &Value,
    access_claims: &Value,
    id_claims: &Value,
) -> Option<String> {
    let objects = [
        Some(value),
        nested_object(value, "metadata"),
        nested_object(value, "attributes"),
        nested_object(value, "credentials"),
    ];

    for object in objects.into_iter().flatten() {
        if let Some(plan_type) = plan_type_from_object(object) {
            return Some(plan_type);
        }
    }
    for object in objects.into_iter().flatten() {
        if let Some(plan_type) = plan_type_from_id_token(object.get("id_token")) {
            return Some(plan_type);
        }
    }

    plan_type_from_object(id_claims)
        .or_else(|| plan_type_from_object(access_claims))
        .or_else(|| id_claims.get(AUTH_CLAIM_KEY).and_then(auth_claim_plan_type))
        .or_else(|| {
            access_claims
                .get(AUTH_CLAIM_KEY)
                .and_then(auth_claim_plan_type)
        })
}

pub(crate) fn resolve_usage_plan_type(value: &Value) -> Option<String> {
    clean_codex_plan_type(str_field(value, "plan_type").or_else(|| str_field(value, "planType")))
}

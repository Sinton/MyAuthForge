use crate::codex::{DiagnosticInfo, UsageWindows};
use crate::{AuthFileRecord, InspectResult};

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
    result_from_record_with_details(
        record,
        InspectResultDetails {
            group,
            used_percent,
            reason,
            status_code,
            usage,
            refresh_status: None,
            refresh_message: None,
            diagnostic: DiagnosticInfo::default(),
        },
    )
}

pub(crate) struct InspectResultDetails {
    pub(crate) group: String,
    pub(crate) used_percent: Option<f64>,
    pub(crate) reason: String,
    pub(crate) status_code: Option<u16>,
    pub(crate) usage: UsageWindows,
    pub(crate) refresh_status: Option<String>,
    pub(crate) refresh_message: Option<String>,
    pub(crate) diagnostic: DiagnosticInfo,
}

pub(crate) fn result_from_record_with_details(
    record: AuthFileRecord,
    details: InspectResultDetails,
) -> InspectResult {
    let InspectResultDetails {
        group,
        used_percent,
        reason,
        status_code,
        usage,
        refresh_status,
        refresh_message,
        diagnostic,
    } = details;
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

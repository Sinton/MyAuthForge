use super::io::{create_spool_path, EncryptedSpoolWriter};
use super::stream::stream_sub2api;
use super::types::{PreparedKind, PreparedTask};
use crate::events::emit_task_progress;
use crate::tasks::ensure_task_active;
use crate::token_utils::str_field;
use crate::{DomainError, TaskCancellation, TaskProgressEvent};
use anyhow::Result;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufReader, Cursor};
use std::path::Path;
use std::time::{Duration, Instant};
use tauri::AppHandle;

pub(crate) fn prepare_sub2api_source(
    input_path: Option<&str>,
    json_content: Option<&str>,
    task_id: &str,
    app: Option<&AppHandle>,
    cancellation: Option<&TaskCancellation>,
    event_name: &str,
) -> Result<PreparedTask> {
    ensure_task_active(cancellation)?;
    let fingerprint = single_source_fingerprint(input_path, json_content);
    let spool_path = create_spool_path("sub2api", fingerprint)?;
    let mut writer = EncryptedSpoolWriter::create(&spool_path)?;
    let source = if json_content.is_some_and(|value| !value.trim().is_empty()) {
        "inline"
    } else if input_path.is_some_and(|value| !value.trim().is_empty()) {
        "file"
    } else {
        let _ = fs::remove_file(&spool_path);
        return Err(DomainError::validation(
            "sub2api_source_required",
            "需要提供 Sub2API 文件或 JSON 内容",
        )
        .into());
    };
    let mut accounts = 0usize;
    let mut skipped_invalid = 0usize;
    let parsed = {
        let mut last_emit = Instant::now();
        let mut on_account = |account: Value| -> Result<()> {
            ensure_task_active(cancellation)?;
            let credentials = account.get("credentials").unwrap_or(&Value::Null);
            let email = str_field(credentials, "email").or_else(|| str_field(&account, "name"));
            if email.is_none_or(|value| value.trim().is_empty()) {
                skipped_invalid += 1;
            }
            writer.write_value(&account)?;
            accounts += 1;
            if last_emit.elapsed() >= Duration::from_millis(100) {
                emit_sub2api_prepare_progress(app, event_name, task_id, accounts, skipped_invalid);
                last_emit = Instant::now();
            }
            Ok(())
        };

        if let Some(content) = json_content.filter(|value| !value.trim().is_empty()) {
            stream_sub2api(Cursor::new(content.as_bytes()), &mut on_account)
        } else {
            let path = Path::new(input_path.unwrap_or_default());
            let file = File::open(path).map_err(|error| {
                DomainError::io(
                    "sub2api_source_read_failed",
                    format!("无法读取 Sub2API 文件: {}", path.display()),
                )
                .with_source(error)
            })?;
            stream_sub2api(BufReader::new(file), &mut on_account)
        }
    };

    let proxies = match parsed {
        Ok(proxies) => proxies,
        Err(error) => {
            drop(writer);
            let _ = fs::remove_file(&spool_path);
            return Err(error);
        }
    };
    let spool_cipher = writer.finish()?;
    emit_sub2api_prepare_progress(app, event_name, task_id, accounts, skipped_invalid);

    Ok(PreparedTask {
        id: String::new(),
        kind: PreparedKind::Sub2api,
        fingerprint,
        spool_path,
        spool_cipher,
        accounts,
        proxies,
        source_files: usize::from(source == "file"),
        source_contents: usize::from(source == "inline"),
        duplicates_skipped: 0,
        skipped_invalid,
        issues: Vec::new(),
    })
}

pub(crate) fn single_source_fingerprint(
    input_path: Option<&str>,
    json_content: Option<&str>,
) -> u64 {
    let mut hasher = DefaultHasher::new();
    "sub2api".hash(&mut hasher);
    input_path
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .hash(&mut hasher);
    json_content.unwrap_or_default().hash(&mut hasher);
    hasher.finish()
}

fn emit_sub2api_prepare_progress(
    app: Option<&AppHandle>,
    event_name: &str,
    task_id: &str,
    accounts: usize,
    skipped_invalid: usize,
) {
    emit_task_progress(
        app,
        event_name,
        TaskProgressEvent {
            task_id: task_id.into(),
            phase: "parsing".into(),
            processed: accounts,
            total: 0,
            counts: BTreeMap::from([
                ("accounts".into(), accounts),
                ("skipped_invalid".into(), skipped_invalid),
            ]),
            message: format!("已流式解析 {accounts} 个账号"),
            performance: None,
        },
    );
}

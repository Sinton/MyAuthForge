use super::io::{create_spool_path, EncryptedSpoolWriter};
use super::types::{PreparedKind, PreparedTask};
use crate::auth::{parse_source_files_for_sub2api, parse_token_json_for_sub2api};
use crate::events::{emit_task_progress, task_id_or_default};
use crate::filesystem::collect_json_files;
use crate::tasks::ensure_task_active;
use crate::{ConvertRequest, TaskCancellation, TaskProgressEvent};
use anyhow::Result;
use chrono::Utc;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use tauri::AppHandle;

const PREPARE_FILE_BATCH_SIZE: usize = 256;

#[derive(Debug, Clone, Copy)]
struct PrepareProgress {
    processed: usize,
    total: usize,
    accounts: usize,
    duplicates_skipped: usize,
    skipped_invalid: usize,
}

pub(crate) fn prepare_convert_source(
    request: &ConvertRequest,
    app: Option<&AppHandle>,
    cancellation: Option<&TaskCancellation>,
    event_name: &str,
) -> Result<PreparedTask> {
    ensure_task_active(cancellation)?;
    let fingerprint = convert_source_fingerprint(request);
    let spool_path = create_spool_path("convert", fingerprint)?;
    let mut writer = EncryptedSpoolWriter::create(&spool_path)?;
    let source_files = collect_json_files(&request.input_paths, request.recursive)?;
    let source_files_len = source_files.len();
    let total = source_files_len + request.json_contents.len();
    let task_id = task_id_or_default(&request.task_id, "convert");
    let now = Utc::now();
    let mut seen = HashSet::new();
    let mut accounts = 0usize;
    let mut duplicates_skipped = 0usize;
    let mut skipped_invalid = 0usize;
    let mut issues = Vec::new();
    let mut processed = 0usize;

    emit_prepare_progress(
        app,
        event_name,
        &task_id,
        PrepareProgress {
            processed,
            total,
            accounts,
            duplicates_skipped,
            skipped_invalid,
        },
    );

    let result = (|| {
        for (batch_index, batch) in source_files.chunks(PREPARE_FILE_BATCH_SIZE).enumerate() {
            ensure_task_active(cancellation)?;
            let batch_offset = batch_index * PREPARE_FILE_BATCH_SIZE;
            for (index, parsed) in parse_source_files_for_sub2api(batch, now) {
                ensure_task_active(cancellation)?;
                match parsed {
                    Ok(parsed) if seen.insert(parsed.email.to_ascii_lowercase()) => {
                        writer.write_value(&parsed.account)?;
                        accounts += 1;
                    }
                    Ok(_) => duplicates_skipped += 1,
                    Err(message) => {
                        skipped_invalid += 1;
                        let source = source_files
                            .get(batch_offset + index)
                            .map(|path| path.display().to_string())
                            .unwrap_or_else(|| format!("file#{}", batch_offset + index));
                        issues.push(format!("{source}: {message}"));
                    }
                }
            }
            processed += batch.len();
            emit_prepare_progress(
                app,
                event_name,
                &task_id,
                PrepareProgress {
                    processed,
                    total,
                    accounts,
                    duplicates_skipped,
                    skipped_invalid,
                },
            );
        }

        for item in &request.json_contents {
            ensure_task_active(cancellation)?;
            match parse_token_json_for_sub2api(&item.content, &item.name, now) {
                Ok(parsed) if seen.insert(parsed.email.to_ascii_lowercase()) => {
                    writer.write_value(&parsed.account)?;
                    accounts += 1;
                }
                Ok(_) => duplicates_skipped += 1,
                Err(error) => {
                    skipped_invalid += 1;
                    issues.push(format!("{}: {error}", item.name));
                }
            }
            processed += 1;
            emit_prepare_progress(
                app,
                event_name,
                &task_id,
                PrepareProgress {
                    processed,
                    total,
                    accounts,
                    duplicates_skipped,
                    skipped_invalid,
                },
            );
        }
        Ok(())
    })();

    if let Err(error) = result {
        drop(writer);
        let _ = fs::remove_file(&spool_path);
        return Err(error);
    }

    let spool_cipher = writer.finish()?;
    Ok(PreparedTask {
        id: String::new(),
        kind: PreparedKind::Convert,
        fingerprint,
        spool_path,
        spool_cipher,
        accounts,
        proxies: Value::Array(Vec::new()),
        source_files: source_files_len,
        source_contents: request.json_contents.len(),
        duplicates_skipped,
        skipped_invalid,
        issues,
    })
}

pub(crate) fn convert_source_fingerprint(request: &ConvertRequest) -> u64 {
    let mut hasher = DefaultHasher::new();
    "convert".hash(&mut hasher);
    request.recursive.hash(&mut hasher);
    for path in &request.input_paths {
        path.trim().to_ascii_lowercase().hash(&mut hasher);
    }
    for item in &request.json_contents {
        item.name.hash(&mut hasher);
        item.content.hash(&mut hasher);
    }
    hasher.finish()
}

fn emit_prepare_progress(
    app: Option<&AppHandle>,
    event_name: &str,
    task_id: &str,
    progress: PrepareProgress,
) {
    emit_task_progress(
        app,
        event_name,
        TaskProgressEvent {
            task_id: task_id.into(),
            phase: "parsing".into(),
            processed: progress.processed,
            total: progress.total,
            counts: BTreeMap::from([
                ("accounts".into(), progress.accounts),
                ("duplicates_skipped".into(), progress.duplicates_skipped),
                ("skipped_invalid".into(), progress.skipped_invalid),
            ]),
            message: format!(
                "已解析 {}/{} 个认证来源",
                progress.processed, progress.total
            ),
            performance: None,
        },
    );
}

use crate::events::emit_task_progress;
use crate::prepared::PreparedTask;
use crate::tasks::ensure_task_active;
use crate::transaction::WriteTransaction;
use crate::{DomainError, NamedJsonContent, TaskCancellation, TaskProgressEvent};
use anyhow::Result;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::AppHandle;

pub(crate) struct OutputProgress<'a> {
    pub(crate) app: Option<&'a AppHandle>,
    pub(crate) event_name: &'a str,
    pub(crate) task_id: &'a str,
    pub(crate) cancellation: Option<&'a TaskCancellation>,
}

pub(crate) struct ChunkWriteResult {
    pub(crate) part_files: Vec<String>,
    pub(crate) part_texts: Vec<NamedJsonContent>,
}

pub(crate) fn write_sub2api_document_to_path(
    prepared: &PreparedTask,
    exported_at: &str,
    path: &Path,
    progress: &OutputProgress<'_>,
    transaction: &mut WriteTransaction,
) -> Result<()> {
    let file = transaction.stage_file(path)?;
    let mut writer = BufWriter::new(file);
    write_document(&mut writer, prepared, exported_at, progress)?;
    writer.flush()?;
    writer.get_ref().sync_all()?;
    Ok(())
}

pub(crate) fn write_sub2api_document_to_string(
    prepared: &PreparedTask,
    exported_at: &str,
    progress: &OutputProgress<'_>,
) -> Result<String> {
    let mut bytes = Vec::new();
    write_document(&mut bytes, prepared, exported_at, progress)?;
    String::from_utf8(bytes).map_err(Into::into)
}

pub(crate) fn write_sub2api_chunks(
    prepared: &PreparedTask,
    exported_at: &str,
    chunk_size: usize,
    output_prefix: Option<&Path>,
    progress: &OutputProgress<'_>,
    transaction: &mut WriteTransaction,
) -> Result<ChunkWriteResult> {
    if chunk_size == 0 {
        return Err(DomainError::validation("invalid_chunk_size", "分片大小必须大于 0").into());
    }
    let mut part_files = Vec::new();
    let mut part_texts = Vec::new();
    let mut current_file: Option<(PathBuf, BufWriter<File>)> = None;
    let mut current_memory: Option<Vec<u8>> = None;
    let mut current_part = 0usize;
    let mut current_part_accounts = 0usize;
    let mut processed = 0usize;
    let mut last_emit = Instant::now();

    prepared.for_each_account(|_, account| {
        ensure_task_active(progress.cancellation)?;
        if current_part_accounts == 0 {
            current_part += 1;
            if let Some(prefix) = output_prefix {
                let path =
                    PathBuf::from(format!("{}-part{:02}.json", prefix.display(), current_part));
                let mut writer = BufWriter::new(transaction.stage_file(&path)?);
                write_header(&mut writer, exported_at, &prepared.proxies)?;
                current_file = Some((path, writer));
            } else {
                let mut writer = Vec::new();
                write_header(&mut writer, exported_at, &prepared.proxies)?;
                current_memory = Some(writer);
            }
        }

        if let Some((_, writer)) = current_file.as_mut() {
            write_account(writer, &account, current_part_accounts > 0)?;
        } else if let Some(writer) = current_memory.as_mut() {
            write_account(writer, &account, current_part_accounts > 0)?;
        }
        current_part_accounts += 1;
        processed += 1;

        if current_part_accounts == chunk_size || processed == prepared.accounts {
            if let Some((path, mut writer)) = current_file.take() {
                write_footer(&mut writer)?;
                writer.flush()?;
                writer.get_ref().sync_all()?;
                part_files.push(path.display().to_string());
            }
            if let Some(mut writer) = current_memory.take() {
                write_footer(&mut writer)?;
                part_texts.push(NamedJsonContent {
                    name: format!("part{current_part:02}.json"),
                    content: String::from_utf8(writer)?,
                });
            }
            current_part_accounts = 0;
        }

        if last_emit.elapsed() >= Duration::from_millis(100) || processed == prepared.accounts {
            emit_output_progress(
                progress,
                processed,
                prepared.accounts,
                current_part,
                "正在写入分片",
            );
            last_emit = Instant::now();
        }
        Ok(())
    })?;

    Ok(ChunkWriteResult {
        part_files,
        part_texts,
    })
}

fn write_document<W: Write>(
    writer: &mut W,
    prepared: &PreparedTask,
    exported_at: &str,
    progress: &OutputProgress<'_>,
) -> Result<()> {
    write_header(writer, exported_at, &prepared.proxies)?;
    let mut processed = 0usize;
    let mut last_emit = Instant::now();
    prepared.for_each_account(|_, account| {
        ensure_task_active(progress.cancellation)?;
        write_account(writer, &account, processed > 0)?;
        processed += 1;
        if last_emit.elapsed() >= Duration::from_millis(100) || processed == prepared.accounts {
            emit_output_progress(
                progress,
                processed,
                prepared.accounts,
                usize::from(processed > 0),
                "正在写入账号数据",
            );
            last_emit = Instant::now();
        }
        Ok(())
    })?;
    write_footer(writer)
}

fn write_header<W: Write>(writer: &mut W, exported_at: &str, proxies: &Value) -> Result<()> {
    writer.write_all(b"{\n  \"exported_at\": ")?;
    serde_json::to_writer(&mut *writer, exported_at)?;
    writer.write_all(b",\n  \"proxies\": ")?;
    serde_json::to_writer(&mut *writer, proxies)?;
    writer.write_all(b",\n  \"accounts\": [")?;
    Ok(())
}

fn write_account<W: Write>(writer: &mut W, account: &Value, has_previous: bool) -> Result<()> {
    if has_previous {
        writer.write_all(b",")?;
    }
    writer.write_all(b"\n    ")?;
    serde_json::to_writer(&mut *writer, account)?;
    Ok(())
}

fn write_footer<W: Write>(writer: &mut W) -> Result<()> {
    writer.write_all(b"\n  ]\n}\n")?;
    Ok(())
}

fn emit_output_progress(
    progress: &OutputProgress<'_>,
    processed: usize,
    total: usize,
    parts: usize,
    message: &str,
) {
    emit_task_progress(
        progress.app,
        progress.event_name,
        TaskProgressEvent {
            task_id: progress.task_id.into(),
            phase: "writing".into(),
            processed,
            total,
            counts: BTreeMap::from([("accounts".into(), processed), ("parts".into(), parts)]),
            message: format!("{message}：{processed}/{total}"),
            performance: None,
        },
    );
}

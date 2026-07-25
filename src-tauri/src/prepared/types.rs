use crate::DomainError;
use anyhow::Result;
use serde_json::Value;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PreparedKind {
    Convert,
    Sub2api,
}

#[derive(Debug, Clone)]
pub(crate) struct PreparedTask {
    pub(crate) id: String,
    pub(crate) kind: PreparedKind,
    pub(crate) fingerprint: u64,
    pub(crate) spool_path: PathBuf,
    pub(crate) accounts: usize,
    pub(crate) proxies: Value,
    pub(crate) source_files: usize,
    pub(crate) source_contents: usize,
    pub(crate) duplicates_skipped: usize,
    pub(crate) skipped_invalid: usize,
    pub(crate) issues: Vec<String>,
}

impl PreparedTask {
    pub(crate) fn for_each_account<F>(&self, mut handler: F) -> Result<()>
    where
        F: FnMut(usize, Value) -> Result<()>,
    {
        let reader = BufReader::new(File::open(&self.spool_path).map_err(|error| {
            DomainError::io(
                "prepared_cache_read_failed",
                format!("无法读取预处理数据: {}", self.spool_path.display()),
            )
            .with_source(error)
        })?);
        for (index, line) in reader.lines().enumerate() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let account = serde_json::from_str(&line).map_err(|error| {
                DomainError::internal(
                    "prepared_cache_corrupted",
                    format!("预处理账号数据损坏: 第 {} 条", index + 1),
                )
                .with_source(error)
            })?;
            handler(index, account)?;
        }
        Ok(())
    }

    pub(crate) fn cleanup(&self) {
        let _ = fs::remove_file(&self.spool_path);
    }
}

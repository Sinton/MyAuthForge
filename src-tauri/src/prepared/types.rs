use super::io::{for_each_spool_value, SpoolCipher};
use anyhow::Result;
use serde_json::Value;
use std::fs;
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
    pub(super) spool_cipher: SpoolCipher,
    pub(crate) accounts: usize,
    pub(crate) proxies: Value,
    pub(crate) source_files: usize,
    pub(crate) source_contents: usize,
    pub(crate) duplicates_skipped: usize,
    pub(crate) skipped_invalid: usize,
    pub(crate) issues: Vec<String>,
}

impl PreparedTask {
    pub(crate) fn for_each_account<F>(&self, handler: F) -> Result<()>
    where
        F: FnMut(usize, Value) -> Result<()>,
    {
        let records = for_each_spool_value(&self.spool_path, &self.spool_cipher, handler)?;
        if records != self.accounts {
            return Err(crate::DomainError::internal(
                "prepared_cache_record_count_mismatch",
                format!(
                    "预处理缓存账号数量不一致: 预期 {}，实际 {records}",
                    self.accounts
                ),
            )
            .into());
        }
        Ok(())
    }

    pub(crate) fn cleanup(&self) {
        let _ = fs::remove_file(&self.spool_path);
    }
}

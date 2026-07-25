use super::candidates::{candidate, OutputPathCandidate};
use crate::filesystem::safe_file_name;
use crate::prepared::PreparedTask;
use crate::token_utils::str_field;
use crate::MAX_REVERSE_BATCH_SIZE;
use anyhow::Result;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) fn reverse_output_candidates_for_prepared(
    prepared: &PreparedTask,
    output_dir: Option<&str>,
    batch_size: Option<usize>,
) -> Result<Vec<OutputPathCandidate>> {
    let Some(output_dir) = output_dir
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
    else {
        return Ok(Vec::new());
    };
    let mut candidates =
        Vec::with_capacity(prepared.accounts.saturating_sub(prepared.skipped_invalid));
    let mut export_index = 0usize;
    prepared.for_each_account(|_, account| {
        let credentials = account.get("credentials").unwrap_or(&Value::Null);
        let email = str_field(credentials, "email")
            .or_else(|| str_field(&account, "name"))
            .unwrap_or_default();
        if !email.is_empty() {
            candidates.push(candidate(
                reverse_output_path(&output_dir, &email, export_index, batch_size),
                "CPA/Token 反导出文件",
            ));
            export_index += 1;
        }
        Ok(())
    })?;
    Ok(candidates)
}

pub(crate) fn normalized_reverse_batch_size(batch_size: Option<usize>) -> Option<usize> {
    batch_size.map(|size| size.clamp(1, MAX_REVERSE_BATCH_SIZE))
}

pub(crate) fn reverse_output_path(
    output_dir: &Path,
    email: &str,
    export_index: usize,
    batch_size: Option<usize>,
) -> PathBuf {
    let file_name = format!("{}.json", safe_file_name(email));
    match batch_size {
        Some(size) => output_dir
            .join(format!("batch-{:03}", export_index / size + 1))
            .join(file_name),
        None => output_dir.join(file_name),
    }
}

pub(crate) fn reverse_progress_counts(
    generated: usize,
    written: usize,
    skipped: usize,
    batches: usize,
) -> BTreeMap<String, usize> {
    BTreeMap::from([
        ("generated".into(), generated),
        ("written".into(), written),
        ("skipped".into(), skipped),
        ("batches".into(), batches),
    ])
}

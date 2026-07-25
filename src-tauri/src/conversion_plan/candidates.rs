use crate::{DomainError, OutputConflictItem, OutputConflictSummary};
use anyhow::Result;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(crate) struct OutputPathCandidate {
    pub(crate) path: PathBuf,
    pub(crate) source: String,
}

pub(crate) fn ensure_no_output_conflicts(
    task: &str,
    candidates: Vec<OutputPathCandidate>,
    overwrite_existing: Option<bool>,
) -> Result<()> {
    let summary = detect_output_conflicts(task, candidates)?;
    if summary.conflicts.is_empty() {
        return Ok(());
    }
    let blocking = summary
        .conflicts
        .iter()
        .filter(|item| !item.overwritable)
        .collect::<Vec<_>>();
    if !blocking.is_empty() {
        let examples = blocking
            .iter()
            .take(3)
            .map(|item| item.path.as_str())
            .collect::<Vec<_>>()
            .join("；");
        return Err(DomainError::conflict(
            "duplicate_output_path",
            format!(
                "本次任务包含重复输出路径，继续覆盖会丢失账号数据，请先调整来源或输出规则：{}{}",
                examples,
                if blocking.len() > 3 { "；..." } else { "" }
            ),
        )
        .into());
    }
    if overwrite_existing.unwrap_or(false) {
        return Ok(());
    }
    let examples = summary
        .conflicts
        .iter()
        .take(3)
        .map(|item| item.path.as_str())
        .collect::<Vec<_>>()
        .join("；");
    Err(DomainError::conflict(
        "output_conflict",
        format!(
            "输出路径存在冲突，请确认覆盖后重试：{}{}",
            examples,
            if summary.conflicts.len() > 3 {
                "；..."
            } else {
                ""
            }
        ),
    )
    .into())
}

pub(crate) fn detect_output_conflicts(
    task: &str,
    candidates: Vec<OutputPathCandidate>,
) -> Result<OutputConflictSummary> {
    let mut seen = BTreeSet::new();
    let mut conflicts = Vec::new();
    let checked_paths = candidates.len();

    for candidate in candidates {
        let key = normalize_output_key(&candidate.path)?;
        let exists = candidate.path.exists();
        let duplicate_in_batch = !seen.insert(key);
        if exists || duplicate_in_batch {
            let message = match (exists, duplicate_in_batch) {
                (true, true) => "文件已存在，且本次任务会重复写入同一路径",
                (true, false) => "文件已存在，继续执行会覆盖",
                (false, true) => "本次任务会重复写入同一路径",
                (false, false) => "",
            };
            conflicts.push(OutputConflictItem {
                path: candidate.path.display().to_string(),
                source: candidate.source,
                exists,
                duplicate_in_batch,
                overwritable: exists && !duplicate_in_batch,
                message: message.to_string(),
            });
        }
    }

    Ok(OutputConflictSummary {
        task: task.to_string(),
        checked_paths,
        conflicts,
        accounts: None,
        estimated_parts: None,
        source_files: None,
        source_contents: None,
        duplicates_skipped: None,
        skipped_invalid: None,
        prepared_task_id: None,
    })
}

pub(crate) fn candidate(path: PathBuf, source: &str) -> OutputPathCandidate {
    OutputPathCandidate {
        path,
        source: source.to_string(),
    }
}

fn normalize_output_key(path: &Path) -> Result<String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    Ok(absolute
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase())
}

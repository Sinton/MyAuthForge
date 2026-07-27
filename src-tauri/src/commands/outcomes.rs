use crate::{
    ConvertSummary, InspectSummary, OutputConflictSummary, ReverseSummary, SplitSummary,
    Sub2apiPreviewSummary, TaskOutcome,
};
use serde_json::json;

pub(super) fn inspect_outcome(summary: &InspectSummary) -> TaskOutcome {
    TaskOutcome::new(json!({
        "total": summary.total,
        "counts": &summary.counts,
    }))
}

pub(super) fn convert_outcome(summary: &ConvertSummary) -> TaskOutcome {
    let result_ref = summary
        .output_path
        .clone()
        .or_else(|| summary.part_files.first().cloned());
    TaskOutcome::new(json!({
        "input_files": summary.input_files,
        "input_contents": summary.input_contents,
        "accounts": summary.accounts,
        "duplicates_skipped": summary.duplicates_skipped,
        "skipped_invalid": summary.skipped_invalid,
        "issues": summary.issues.len(),
        "output_path": &summary.output_path,
        "part_files": &summary.part_files,
        "memory_output": summary.json_text.is_some() || !summary.part_texts.is_empty(),
    }))
    .with_result_ref(result_ref)
}

pub(super) fn preflight_outcome(summary: &OutputConflictSummary) -> TaskOutcome {
    TaskOutcome::new(json!({
        "task": &summary.task,
        "checked_paths": summary.checked_paths,
        "conflicts": summary.conflicts.len(),
        "accounts": summary.accounts,
        "estimated_parts": summary.estimated_parts,
        "source_files": summary.source_files,
        "source_contents": summary.source_contents,
        "duplicates_skipped": summary.duplicates_skipped,
        "skipped_invalid": summary.skipped_invalid,
    }))
}

pub(super) fn reverse_outcome(summary: &ReverseSummary) -> TaskOutcome {
    TaskOutcome::new(json!({
        "accounts": summary.accounts,
        "written": summary.written,
        "skipped": summary.skipped,
        "output_dir": &summary.output_dir,
        "batch_size": summary.batch_size,
        "batches": summary.batches,
        "batch_directories": &summary.batch_directories,
        "memory_files": summary.files.len(),
    }))
    .with_result_ref(summary.output_dir.clone())
}

pub(super) fn split_outcome(summary: &SplitSummary) -> TaskOutcome {
    TaskOutcome::new(json!({
        "accounts": summary.accounts,
        "chunk_size": summary.chunk_size,
        "part_files": &summary.part_files,
        "memory_parts": summary.part_texts.len(),
    }))
    .with_result_ref(summary.part_files.first().cloned())
}

pub(super) fn preview_outcome(summary: &Sub2apiPreviewSummary) -> TaskOutcome {
    TaskOutcome::new(json!({
        "accounts": summary.accounts,
        "chunk_size": summary.chunk_size,
        "estimated_parts": summary.estimated_parts,
        "source": &summary.source,
        "output_prefix": &summary.output_prefix,
        "issues": summary.issues.len(),
    }))
}

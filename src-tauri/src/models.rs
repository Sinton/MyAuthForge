use crate::NamedJsonContent;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Serialize, Deserialize)]
pub struct ConvertSummary {
    pub input_files: usize,
    pub input_contents: usize,
    pub accounts: usize,
    pub duplicates_skipped: usize,
    pub skipped_invalid: usize,
    pub issues: Vec<String>,
    pub output_path: Option<String>,
    pub json_text: Option<String>,
    pub part_files: Vec<String>,
    pub part_texts: Vec<NamedJsonContent>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReverseSummary {
    pub accounts: usize,
    pub written: usize,
    pub skipped: usize,
    pub output_dir: Option<String>,
    pub files: Vec<NamedJsonContent>,
    pub batch_size: Option<usize>,
    pub batches: usize,
    pub batch_directories: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SplitSummary {
    pub accounts: usize,
    pub chunk_size: usize,
    pub part_files: Vec<String>,
    pub part_texts: Vec<NamedJsonContent>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Sub2apiPreviewSummary {
    pub prepared_task_id: Option<String>,
    pub accounts: usize,
    pub chunk_size: usize,
    pub estimated_parts: usize,
    pub source: String,
    pub output_prefix: Option<String>,
    pub issues: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OutputConflictItem {
    pub path: String,
    pub source: String,
    pub exists: bool,
    pub duplicate_in_batch: bool,
    pub overwritable: bool,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OutputConflictSummary {
    pub task: String,
    pub checked_paths: usize,
    pub conflicts: Vec<OutputConflictItem>,
    pub accounts: Option<usize>,
    pub estimated_parts: Option<usize>,
    pub source_files: Option<usize>,
    pub source_contents: Option<usize>,
    pub duplicates_skipped: Option<usize>,
    pub skipped_invalid: Option<usize>,
    pub prepared_task_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct InspectResult {
    pub auth_index: String,
    pub name: String,
    pub provider: String,
    pub email: String,
    pub account_id: String,
    pub source: String,
    pub path: String,
    pub size: u64,
    pub modtime: String,
    pub status: String,
    pub status_message: String,
    pub disabled: bool,
    pub unavailable: bool,
    pub account_type: Option<String>,
    pub plan_type: Option<String>,
    pub account: Option<String>,
    pub last_refresh: Option<String>,
    pub expires_at: Option<String>,
    pub group: String,
    pub used_percent: Option<f64>,
    pub primary_used_percent: Option<f64>,
    pub primary_reset_at: Option<String>,
    pub secondary_used_percent: Option<f64>,
    pub secondary_reset_at: Option<String>,
    pub reason: String,
    pub status_code: Option<u16>,
    pub refresh_status: Option<String>,
    pub refresh_message: Option<String>,
    pub error_type: Option<String>,
    pub error_code: Option<String>,
    pub diagnostic_message: Option<String>,
    pub raw_response: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct InspectSummary {
    pub total: usize,
    pub results: Vec<InspectResult>,
    pub counts: BTreeMap<String, usize>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct InspectResultPage {
    pub task_id: String,
    pub page: usize,
    pub page_size: usize,
    pub total: usize,
    pub unfiltered_total: usize,
    pub total_pages: usize,
    pub counts: BTreeMap<String, usize>,
    pub results: Vec<InspectResult>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TaskProgressEvent {
    pub task_id: String,
    pub phase: String,
    pub processed: usize,
    pub total: usize,
    pub counts: BTreeMap<String, usize>,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct InspectResultBatchEvent {
    pub task_id: String,
    pub processed: usize,
    pub total: usize,
    pub counts: BTreeMap<String, usize>,
    pub results: Vec<InspectResult>,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TrashMoveItem {
    pub source: String,
    pub destination: Option<String>,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TrashMoveSummary {
    pub requested: usize,
    pub moved: usize,
    pub skipped: usize,
    pub trash_dir: String,
    pub results: Vec<TrashMoveItem>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AuthFileRecord {
    pub auth_index: String,
    pub name: String,
    pub provider: String,
    pub email: String,
    pub account_id: String,
    pub status: String,
    pub status_message: String,
    pub disabled: bool,
    pub unavailable: bool,
    pub source: String,
    pub path: String,
    pub size: u64,
    pub modtime: String,
    pub account_type: Option<String>,
    pub plan_type: Option<String>,
    pub account: Option<String>,
    pub last_refresh: Option<String>,
    pub expires_at: Option<String>,
}

use crate::{
    DomainError, InspectActionFilter, InspectBulkMoveRequest, InspectBulkPreview,
    InspectBulkPreviewRequest, InspectProcessFilter, InspectResult, InspectResultPage,
    InspectResultPageRequest,
};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const RESULT_CACHE_TTL: Duration = Duration::from_secs(24 * 60 * 60);
const MAX_RESULT_TASKS: usize = 4;
const MAX_RESULTS_PER_TASK: usize = 100_000;
const MAX_RESULT_PAGE_SIZE: usize = 200;
const RESULT_CACHE_SCHEMA_VERSION: u32 = 1;
static RESULT_CACHE_NONCE: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct InspectResultCache {
    directory: Arc<PathBuf>,
    inner: Arc<Mutex<InspectResultStore>>,
}

#[derive(Default)]
struct InspectResultStore {
    entries: BTreeMap<String, InspectResultEntry>,
    order: VecDeque<String>,
}

struct InspectResultEntry {
    path: PathBuf,
    metadata_path: PathBuf,
    writer: Option<BufWriter<File>>,
    position: u64,
    index: Vec<InspectResultIndex>,
    expected_results: usize,
    needs_reindex: bool,
    counts: BTreeMap<String, usize>,
    last_accessed_at: Instant,
}

struct InspectResultIndex {
    offset: u64,
    action: String,
    needs_action: bool,
    email: String,
    path: String,
}

#[derive(Serialize, Deserialize)]
struct PersistedInspectResultMetadata {
    schema_version: u32,
    task_id: String,
    data_file: String,
    result_count: usize,
    counts: BTreeMap<String, usize>,
}

impl Default for InspectResultCache {
    fn default() -> Self {
        Self::new(
            std::env::temp_dir()
                .join("sub2api-forge")
                .join("inspect-results"),
        )
    }
}

impl Drop for InspectResultStore {
    fn drop(&mut self) {
        for entry in self.entries.values_mut() {
            if entry.writer.take().is_some() {
                let _ = fs::remove_file(&entry.path);
                let _ = fs::remove_file(&entry.metadata_path);
            }
        }
    }
}

impl InspectResultCache {
    pub fn new(directory: PathBuf) -> Self {
        let _ = fs::create_dir_all(&directory);
        cleanup_stale_files(&directory);
        let store = restore_completed_entries(&directory);
        Self {
            directory: Arc::new(directory),
            inner: Arc::new(Mutex::new(store)),
        }
    }

    pub(crate) fn begin(&self, task_id: &str) -> Result<()> {
        let mut store = self.store();
        prune_store(&mut store);
        remove_entry(&mut store, task_id);
        reserve_entry_slot(&mut store)?;
        let path = result_cache_path(&self.directory, task_id);
        let metadata_path = result_metadata_path(&path);
        let writer = BufWriter::new(open_cache_file(&path)?);
        store.order.push_back(task_id.to_string());
        store.entries.insert(
            task_id.to_string(),
            InspectResultEntry {
                path,
                metadata_path,
                writer: Some(writer),
                position: 0,
                index: Vec::new(),
                expected_results: 0,
                needs_reindex: false,
                counts: BTreeMap::new(),
                last_accessed_at: Instant::now(),
            },
        );
        Ok(())
    }

    pub(crate) fn append(&self, task_id: &str, results: &[InspectResult]) -> Result<()> {
        if results.is_empty() {
            return Ok(());
        }
        let mut store = self.store();
        prune_store(&mut store);
        let entry = store.entries.get_mut(task_id).ok_or_else(cache_expired)?;
        if entry.index.len().saturating_add(results.len()) > MAX_RESULTS_PER_TASK {
            return Err(DomainError::validation(
                "inspect_result_cache_limit_exceeded",
                format!("单次巡检结果最多缓存 {MAX_RESULTS_PER_TASK} 条"),
            )
            .into());
        }
        let writer = entry.writer.as_mut().ok_or_else(|| {
            DomainError::conflict(
                "inspect_result_cache_closed",
                "巡检结果缓存已经完成，不能继续追加",
            )
        })?;
        for result in results {
            let bytes = serde_json::to_vec(result).map_err(|error| {
                DomainError::internal("inspect_result_serialize_failed", "无法序列化巡检结果缓存")
                    .with_source(error)
            })?;
            let action = recommendation_key(result).to_string();
            entry.index.push(InspectResultIndex {
                offset: entry.position,
                needs_action: action != "keep" && action != "pending",
                action,
                email: result.email.to_ascii_lowercase(),
                path: result.path.clone(),
            });
            writer.write_all(&bytes)?;
            writer.write_all(b"\n")?;
            entry.position += bytes.len() as u64 + 1;
        }
        writer.flush()?;
        entry.last_accessed_at = Instant::now();
        Ok(())
    }

    pub(crate) fn complete(&self, task_id: &str, counts: BTreeMap<String, usize>) -> Result<()> {
        let mut store = self.store();
        prune_store(&mut store);
        let entry = store.entries.get_mut(task_id).ok_or_else(cache_expired)?;
        if let Some(mut writer) = entry.writer.take() {
            writer.flush()?;
            writer.get_ref().sync_all()?;
        }
        entry.counts = counts;
        entry.index.sort_by(|left, right| {
            left.action
                .cmp(&right.action)
                .then_with(|| left.email.cmp(&right.email))
        });
        entry.expected_results = entry.index.len();
        write_result_metadata(task_id, entry)?;
        entry.last_accessed_at = Instant::now();
        Ok(())
    }

    pub(crate) fn abort(&self, task_id: &str) {
        let mut store = self.store();
        remove_entry(&mut store, task_id);
    }

    pub(crate) fn page(&self, request: InspectResultPageRequest) -> Result<InspectResultPage> {
        validate_page_request(&request)?;
        let mut store = self.store();
        prune_store(&mut store);
        let entry = store
            .entries
            .get_mut(&request.task_id)
            .ok_or_else(cache_expired)?;
        if entry.writer.is_some() {
            return Err(DomainError::conflict(
                "inspect_result_cache_not_ready",
                "巡检结果仍在写入，请等待任务完成",
            )
            .into());
        }
        ensure_index_loaded(entry)?;
        entry.last_accessed_at = Instant::now();
        let process_filter = request.process_filter.unwrap_or(InspectProcessFilter::All);
        let action_filter = request.action_filter.unwrap_or(InspectActionFilter::All);
        let matching = entry
            .index
            .iter()
            .filter(|item| matches_filter(item, process_filter, action_filter))
            .collect::<Vec<_>>();
        let total = matching.len();
        let total_pages = total.div_ceil(request.page_size).max(1);
        let page = request.page.min(total_pages);
        let start = (page - 1) * request.page_size;
        let end = (start + request.page_size).min(total);
        let mut reader = BufReader::new(File::open(&entry.path).map_err(|error| {
            DomainError::io(
                "inspect_result_cache_read_failed",
                format!("无法读取巡检结果缓存: {}", entry.path.display()),
            )
            .with_source(error)
        })?);
        let mut results = Vec::with_capacity(end.saturating_sub(start));
        for item in &matching[start..end] {
            reader.seek(SeekFrom::Start(item.offset))?;
            let mut line = String::new();
            reader.read_line(&mut line)?;
            let result = serde_json::from_str(line.trim_end()).map_err(|error| {
                DomainError::internal("inspect_result_cache_corrupted", "巡检结果缓存内容损坏")
                    .with_source(error)
            })?;
            results.push(result);
        }
        Ok(InspectResultPage {
            task_id: request.task_id,
            page,
            page_size: request.page_size,
            total,
            unfiltered_total: entry.index.len(),
            total_pages,
            counts: entry.counts.clone(),
            results,
        })
    }

    pub(crate) fn preview_bulk_move(
        &self,
        request: InspectBulkPreviewRequest,
    ) -> Result<InspectBulkPreview> {
        validate_bulk_selection(
            &request.task_id,
            request.action_filter,
            request.process_filter,
        )?;
        let process_filter = request.process_filter.unwrap_or(InspectProcessFilter::All);
        let mut store = self.store();
        prune_store(&mut store);
        let entry = ready_entry(&mut store, &request.task_id)?;
        let selection = build_bulk_selection(entry, process_filter, request.action_filter);
        Ok(InspectBulkPreview {
            task_id: request.task_id.clone(),
            process_filter,
            action_filter: request.action_filter,
            matching_results: selection.matching_results,
            movable_files: selection.paths.len(),
            skipped_results: selection
                .matching_results
                .saturating_sub(selection.paths.len()),
            sample_accounts: selection.sample_accounts,
            selection_token: bulk_selection_token(
                &request.task_id,
                process_filter,
                request.action_filter,
                &selection.paths,
            ),
        })
    }

    pub(crate) fn bulk_move_paths(&self, request: &InspectBulkMoveRequest) -> Result<Vec<String>> {
        validate_bulk_selection(
            &request.task_id,
            request.action_filter,
            request.process_filter,
        )?;
        let process_filter = request.process_filter.unwrap_or(InspectProcessFilter::All);
        let mut store = self.store();
        prune_store(&mut store);
        let entry = ready_entry(&mut store, &request.task_id)?;
        let selection = build_bulk_selection(entry, process_filter, request.action_filter);
        let token = bulk_selection_token(
            &request.task_id,
            process_filter,
            request.action_filter,
            &selection.paths,
        );
        if request.expected_count != selection.paths.len() || request.selection_token != token {
            return Err(DomainError::conflict(
                "inspect_bulk_selection_changed",
                "巡检结果选择范围已变化，请重新预览后再执行",
            )
            .into());
        }
        if selection.paths.is_empty() {
            return Err(DomainError::validation(
                "inspect_bulk_selection_empty",
                "当前筛选条件下没有可移动的认证文件",
            )
            .into());
        }
        Ok(selection.paths)
    }

    fn store(&self) -> MutexGuard<'_, InspectResultStore> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn recommendation_key(result: &InspectResult) -> &'static str {
    match result.group.as_str() {
        "pending" => "pending",
        "disabled" => "enable",
        "expired" | "invalidated" => "relogin",
        "deactivated" => "delete",
        "exhausted" => "disable",
        "available" => "keep",
        _ => "review",
    }
}

fn matches_filter(
    index: &InspectResultIndex,
    process_filter: InspectProcessFilter,
    action_filter: InspectActionFilter,
) -> bool {
    let process_matches = match process_filter {
        InspectProcessFilter::All => true,
        InspectProcessFilter::Needs => index.needs_action,
        InspectProcessFilter::Ok => !index.needs_action,
    };
    let action_matches =
        action_filter == InspectActionFilter::All || action_filter.as_str() == index.action;
    process_matches && action_matches
}

fn validate_page_request(request: &InspectResultPageRequest) -> Result<()> {
    if request.task_id.trim().is_empty() {
        return Err(DomainError::validation(
            "inspect_result_task_id_required",
            "巡检结果 task_id 不能为空",
        )
        .into());
    }
    if request.page == 0 {
        return Err(
            DomainError::validation("invalid_result_page", "巡检结果页码必须大于 0").into(),
        );
    }
    if request.page_size == 0 || request.page_size > MAX_RESULT_PAGE_SIZE {
        return Err(DomainError::validation(
            "invalid_result_page_size",
            format!("巡检结果每页数量必须在 1-{MAX_RESULT_PAGE_SIZE} 之间"),
        )
        .into());
    }
    Ok(())
}

struct BulkSelection {
    matching_results: usize,
    paths: Vec<String>,
    sample_accounts: Vec<String>,
}

fn ready_entry<'a>(
    store: &'a mut InspectResultStore,
    task_id: &str,
) -> Result<&'a mut InspectResultEntry> {
    let entry = store.entries.get_mut(task_id).ok_or_else(cache_expired)?;
    if entry.writer.is_some() {
        return Err(DomainError::conflict(
            "inspect_result_cache_not_ready",
            "巡检结果仍在写入，请等待任务完成",
        )
        .into());
    }
    ensure_index_loaded(entry)?;
    entry.last_accessed_at = Instant::now();
    Ok(entry)
}

fn build_bulk_selection(
    entry: &InspectResultEntry,
    process_filter: InspectProcessFilter,
    action_filter: InspectActionFilter,
) -> BulkSelection {
    let matching = entry
        .index
        .iter()
        .filter(|item| matches_filter(item, process_filter, action_filter))
        .collect::<Vec<_>>();
    let paths = matching
        .iter()
        .filter_map(|item| {
            let path = item.path.trim();
            (!path.is_empty() && path.to_ascii_lowercase().ends_with(".json"))
                .then_some(path.to_string())
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let sample_accounts = matching
        .iter()
        .map(|item| item.email.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .take(5)
        .collect();
    BulkSelection {
        matching_results: matching.len(),
        paths,
        sample_accounts,
    }
}

fn validate_bulk_selection(
    task_id: &str,
    action_filter: InspectActionFilter,
    _process_filter: Option<InspectProcessFilter>,
) -> Result<()> {
    if task_id.trim().is_empty() {
        return Err(DomainError::validation(
            "inspect_result_task_id_required",
            "巡检结果 task_id 不能为空",
        )
        .into());
    }
    if !action_filter.supports_trash_move() {
        return Err(DomainError::validation(
            "inspect_bulk_action_not_supported",
            "批量移动到废纸箱只支持需重新登录或建议删除的账号",
        )
        .into());
    }
    Ok(())
}

fn bulk_selection_token(
    task_id: &str,
    process_filter: InspectProcessFilter,
    action_filter: InspectActionFilter,
    paths: &[String],
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(task_id.as_bytes());
    hasher.update([0]);
    hasher.update(process_filter.as_str().as_bytes());
    hasher.update([0]);
    hasher.update(action_filter.as_str().as_bytes());
    for path in paths {
        hasher.update([0]);
        hasher.update(path.as_bytes());
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn result_cache_path(directory: &Path, task_id: &str) -> PathBuf {
    let nonce = RESULT_CACHE_NONCE.fetch_add(1, Ordering::Relaxed);
    directory.join(format!(
        "inspect-{task_id}-{}-{nonce}.ndjson",
        std::process::id()
    ))
}

fn result_metadata_path(data_path: &Path) -> PathBuf {
    data_path.with_extension("meta.json")
}

fn open_cache_file(path: &Path) -> Result<File> {
    fs::create_dir_all(path.parent().unwrap_or_else(|| Path::new(".")))?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).map_err(|error| {
        DomainError::io(
            "inspect_result_cache_create_failed",
            format!("无法创建巡检结果缓存: {}", path.display()),
        )
        .with_source(error)
        .into()
    })
}

fn cache_expired() -> DomainError {
    DomainError::not_found(
        "inspect_result_cache_expired",
        "巡检结果缓存已过期，请重新执行巡检",
    )
}

fn prune_store(store: &mut InspectResultStore) {
    let expired = store
        .entries
        .iter()
        .filter_map(|(task_id, entry)| {
            (entry.writer.is_none() && entry.last_accessed_at.elapsed() >= RESULT_CACHE_TTL)
                .then_some(task_id.clone())
        })
        .collect::<Vec<_>>();
    for task_id in expired {
        remove_entry(store, &task_id);
    }
}

fn reserve_entry_slot(store: &mut InspectResultStore) -> Result<()> {
    while store.entries.len() >= MAX_RESULT_TASKS {
        let Some(task_id) = store.order.iter().find_map(|task_id| {
            store
                .entries
                .get(task_id)
                .is_some_and(|entry| entry.writer.is_none())
                .then_some(task_id.clone())
        }) else {
            return Err(DomainError::conflict(
                "inspect_result_cache_capacity_reached",
                format!("并行巡检结果缓存最多支持 {MAX_RESULT_TASKS} 个任务"),
            )
            .into());
        };
        remove_entry(store, &task_id);
    }
    Ok(())
}

fn remove_entry(store: &mut InspectResultStore, task_id: &str) {
    store.order.retain(|item| item != task_id);
    if let Some(mut entry) = store.entries.remove(task_id) {
        entry.writer.take();
        let _ = fs::remove_file(entry.path);
        let _ = fs::remove_file(entry.metadata_path);
    }
}

fn cleanup_stale_files(directory: &Path) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let stale = entry
            .metadata()
            .ok()
            .and_then(|metadata| metadata.modified().ok())
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age >= RESULT_CACHE_TTL);
        let is_cache_file = path
            .extension()
            .is_some_and(|extension| extension == "ndjson")
            || path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".meta.json"));
        if stale && is_cache_file {
            let _ = fs::remove_file(path);
        }
    }
}

fn write_result_metadata(task_id: &str, entry: &InspectResultEntry) -> Result<()> {
    let data_file = entry
        .path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            DomainError::internal(
                "inspect_result_cache_path_invalid",
                "巡检结果缓存文件名无效",
            )
        })?;
    let metadata = PersistedInspectResultMetadata {
        schema_version: RESULT_CACHE_SCHEMA_VERSION,
        task_id: task_id.to_string(),
        data_file: data_file.to_string(),
        result_count: entry.index.len(),
        counts: entry.counts.clone(),
    };
    let bytes = serde_json::to_vec(&metadata)?;
    let mut file = open_metadata_file(&entry.metadata_path)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(())
}

fn open_metadata_file(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    Ok(options.open(path)?)
}

fn restore_completed_entries(directory: &Path) -> InspectResultStore {
    let Ok(entries) = fs::read_dir(directory) else {
        return InspectResultStore::default();
    };
    let mut restored = entries
        .flatten()
        .filter_map(|entry| restore_entry(directory, entry.path()))
        .collect::<Vec<_>>();
    restored.sort_by_key(|(_, modified, _)| *modified);
    while restored.len() > MAX_RESULT_TASKS {
        let (_, _, entry) = restored.remove(0);
        let _ = fs::remove_file(entry.path);
        let _ = fs::remove_file(entry.metadata_path);
    }
    let mut store = InspectResultStore::default();
    for (task_id, _, entry) in restored {
        store.order.push_back(task_id.clone());
        store.entries.insert(task_id, entry);
    }
    store
}

fn restore_entry(
    directory: &Path,
    metadata_path: PathBuf,
) -> Option<(String, std::time::SystemTime, InspectResultEntry)> {
    let name = metadata_path.file_name()?.to_str()?;
    if !name.ends_with(".meta.json") {
        return None;
    }
    let metadata: PersistedInspectResultMetadata =
        serde_json::from_slice(&fs::read(&metadata_path).ok()?).ok()?;
    if metadata.schema_version != RESULT_CACHE_SCHEMA_VERSION
        || metadata.task_id.trim().is_empty()
        || metadata.result_count > MAX_RESULTS_PER_TASK
    {
        return None;
    }
    let data_name = Path::new(&metadata.data_file);
    if data_name.file_name().and_then(|value| value.to_str()) != Some(metadata.data_file.as_str()) {
        return None;
    }
    let path = directory.join(data_name);
    let file_metadata = path.metadata().ok()?;
    if !file_metadata.is_file() {
        return None;
    }
    Some((
        metadata.task_id,
        file_metadata.modified().ok()?,
        InspectResultEntry {
            path,
            metadata_path,
            writer: None,
            position: file_metadata.len(),
            index: Vec::new(),
            expected_results: metadata.result_count,
            needs_reindex: true,
            counts: metadata.counts,
            last_accessed_at: Instant::now(),
        },
    ))
}

fn ensure_index_loaded(entry: &mut InspectResultEntry) -> Result<()> {
    if !entry.needs_reindex {
        return Ok(());
    }
    let mut reader = BufReader::new(File::open(&entry.path)?);
    let mut offset = 0u64;
    let mut index = Vec::with_capacity(entry.expected_results);
    loop {
        let mut line = String::new();
        let bytes = reader.read_line(&mut line)?;
        if bytes == 0 {
            break;
        }
        let result: InspectResult = serde_json::from_str(line.trim_end()).map_err(|error| {
            DomainError::internal("inspect_result_cache_corrupted", "巡检结果缓存内容损坏")
                .with_source(error)
        })?;
        let action = recommendation_key(&result).to_string();
        index.push(InspectResultIndex {
            offset,
            needs_action: action != "keep" && action != "pending",
            action,
            email: result.email.to_ascii_lowercase(),
            path: result.path,
        });
        offset += bytes as u64;
        if index.len() > MAX_RESULTS_PER_TASK {
            return Err(DomainError::validation(
                "inspect_result_cache_limit_exceeded",
                format!("单次巡检结果最多缓存 {MAX_RESULTS_PER_TASK} 条"),
            )
            .into());
        }
    }
    if index.len() != entry.expected_results {
        return Err(DomainError::internal(
            "inspect_result_cache_incomplete",
            "巡检结果缓存数量与索引元数据不一致",
        )
        .into());
    }
    index.sort_by(|left, right| {
        left.action
            .cmp(&right.action)
            .then_with(|| left.email.cmp(&right.email))
    });
    entry.position = offset;
    entry.index = index;
    entry.needs_reindex = false;
    Ok(())
}

#[cfg(test)]
mod tests;

use crate::{DomainError, InspectResult, InspectResultPage, InspectResultPageRequest};
use anyhow::Result;
use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const RESULT_CACHE_TTL: Duration = Duration::from_secs(10 * 60);
const MAX_RESULT_TASKS: usize = 4;
const MAX_RESULTS_PER_TASK: usize = 100_000;
const MAX_RESULT_PAGE_SIZE: usize = 200;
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
    writer: Option<BufWriter<File>>,
    position: u64,
    index: Vec<InspectResultIndex>,
    counts: BTreeMap<String, usize>,
    last_accessed_at: Instant,
}

struct InspectResultIndex {
    offset: u64,
    action: String,
    needs_action: bool,
    email: String,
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
            entry.writer.take();
            let _ = fs::remove_file(&entry.path);
        }
    }
}

impl InspectResultCache {
    pub fn new(directory: PathBuf) -> Self {
        let _ = fs::create_dir_all(&directory);
        cleanup_stale_files(&directory);
        Self {
            directory: Arc::new(directory),
            inner: Arc::new(Mutex::new(InspectResultStore::default())),
        }
    }

    pub(crate) fn begin(&self, task_id: &str) -> Result<()> {
        let mut store = self.store();
        prune_store(&mut store);
        remove_entry(&mut store, task_id);
        reserve_entry_slot(&mut store)?;
        let path = result_cache_path(&self.directory, task_id);
        let writer = BufWriter::new(open_cache_file(&path)?);
        store.order.push_back(task_id.to_string());
        store.entries.insert(
            task_id.to_string(),
            InspectResultEntry {
                path,
                writer: Some(writer),
                position: 0,
                index: Vec::new(),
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
        entry.last_accessed_at = Instant::now();
        let process_filter = request.process_filter.as_deref().unwrap_or("all");
        let action_filter = request.action_filter.as_deref().unwrap_or("all");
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

fn matches_filter(index: &InspectResultIndex, process_filter: &str, action_filter: &str) -> bool {
    let process_matches = match process_filter {
        "all" => true,
        "needs" => index.needs_action,
        "ok" => !index.needs_action,
        _ => false,
    };
    let action_matches = action_filter == "all" || action_filter == index.action;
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
    for (name, value, allowed) in [
        (
            "process_filter",
            request.process_filter.as_deref().unwrap_or("all"),
            ["all", "needs", "ok"].as_slice(),
        ),
        (
            "action_filter",
            request.action_filter.as_deref().unwrap_or("all"),
            [
                "all", "pending", "relogin", "delete", "disable", "enable", "keep", "review",
            ]
            .as_slice(),
        ),
    ] {
        if !allowed.contains(&value) {
            return Err(DomainError::validation(
                "invalid_inspect_result_filter",
                format!("不支持的 {name}: {value}"),
            )
            .into());
        }
    }
    Ok(())
}

fn result_cache_path(directory: &Path, task_id: &str) -> PathBuf {
    let nonce = RESULT_CACHE_NONCE.fetch_add(1, Ordering::Relaxed);
    directory.join(format!(
        "inspect-{task_id}-{}-{nonce}.ndjson",
        std::process::id()
    ))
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
        if stale
            && path
                .extension()
                .is_some_and(|extension| extension == "ndjson")
        {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CommandError;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_NONCE: AtomicU64 = AtomicU64::new(1);

    #[test]
    fn paginates_results_in_recommendation_and_email_order() {
        let (cache, root) = test_cache();
        cache.begin("inspect-page").unwrap();
        cache
            .append(
                "inspect-page",
                &[
                    result("z@example.com", "available"),
                    result("c@example.com", "deactivated"),
                    result("b@example.com", "expired"),
                    result("a@example.com", "exhausted"),
                    result("d@example.com", "disabled"),
                ],
            )
            .unwrap();
        cache
            .complete("inspect-page", BTreeMap::from([("available".into(), 1)]))
            .unwrap();

        let first = cache.page(request("inspect-page", 1, 2)).unwrap();
        let second = cache.page(request("inspect-page", 2, 2)).unwrap();
        assert_eq!(first.total, 5);
        assert_eq!(first.total_pages, 3);
        assert_eq!(emails(&first), vec!["c@example.com", "a@example.com"]);
        assert_eq!(emails(&second), vec!["d@example.com", "z@example.com"]);

        cleanup(cache, root);
    }

    #[test]
    fn applies_process_and_action_filters() {
        let (cache, root) = test_cache();
        cache.begin("inspect-filter").unwrap();
        cache
            .append(
                "inspect-filter",
                &[
                    result("keep@example.com", "available"),
                    result("pending@example.com", "pending"),
                    result("expired@example.com", "expired"),
                    result("disabled@example.com", "disabled"),
                ],
            )
            .unwrap();
        cache.complete("inspect-filter", BTreeMap::new()).unwrap();

        let mut needs_request = request("inspect-filter", 1, 20);
        needs_request.process_filter = Some("needs".into());
        let needs = cache.page(needs_request).unwrap();
        assert_eq!(needs.total, 2);

        let mut relogin_request = request("inspect-filter", 1, 20);
        relogin_request.action_filter = Some("relogin".into());
        let relogin = cache.page(relogin_request).unwrap();
        assert_eq!(emails(&relogin), vec!["expired@example.com"]);

        cleanup(cache, root);
    }

    #[test]
    fn rejects_active_cache_and_invalid_page_size() {
        let (cache, root) = test_cache();
        cache.begin("inspect-active").unwrap();
        cache
            .append("inspect-active", &[result("a@example.com", "available")])
            .unwrap();

        assert_eq!(
            error_code(cache.page(request("inspect-active", 1, 20)).unwrap_err()),
            "inspect_result_cache_not_ready"
        );
        cache.complete("inspect-active", BTreeMap::new()).unwrap();
        assert_eq!(
            error_code(
                cache
                    .page(request("inspect-active", 1, MAX_RESULT_PAGE_SIZE + 1))
                    .unwrap_err()
            ),
            "invalid_result_page_size"
        );

        cleanup(cache, root);
    }

    #[test]
    fn aborts_and_expires_completed_entries() {
        let (cache, root) = test_cache();
        cache.begin("inspect-abort").unwrap();
        cache.abort("inspect-abort");
        assert_eq!(
            error_code(cache.page(request("inspect-abort", 1, 20)).unwrap_err()),
            "inspect_result_cache_expired"
        );

        cache.begin("inspect-expire").unwrap();
        cache.complete("inspect-expire", BTreeMap::new()).unwrap();
        {
            let mut store = cache.store();
            store
                .entries
                .get_mut("inspect-expire")
                .unwrap()
                .last_accessed_at = Instant::now() - RESULT_CACHE_TTL;
        }
        assert_eq!(
            error_code(cache.page(request("inspect-expire", 1, 20)).unwrap_err()),
            "inspect_result_cache_expired"
        );

        cleanup(cache, root);
    }

    #[test]
    fn never_evicts_an_active_result_writer() {
        let (cache, root) = test_cache();
        for index in 0..MAX_RESULT_TASKS {
            cache.begin(&format!("active-{index}")).unwrap();
        }
        let error = cache.begin("active-overflow").unwrap_err();
        assert_eq!(error_code(error), "inspect_result_cache_capacity_reached");

        cache.complete("active-0", BTreeMap::new()).unwrap();
        cache.begin("active-replacement").unwrap();
        cache
            .append(
                "active-replacement",
                &[result("replacement@example.com", "available")],
            )
            .unwrap();

        cleanup(cache, root);
    }

    fn test_cache() -> (InspectResultCache, PathBuf) {
        let nonce = TEST_NONCE.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sub2api-inspect-cache-test-{}-{nonce}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        (InspectResultCache::new(root.clone()), root)
    }

    fn cleanup(cache: InspectResultCache, root: PathBuf) {
        drop(cache);
        let _ = fs::remove_dir_all(root);
    }

    fn request(task_id: &str, page: usize, page_size: usize) -> InspectResultPageRequest {
        InspectResultPageRequest {
            task_id: task_id.into(),
            page,
            page_size,
            process_filter: None,
            action_filter: None,
        }
    }

    fn emails(page: &InspectResultPage) -> Vec<&str> {
        page.results
            .iter()
            .map(|item| item.email.as_str())
            .collect()
    }

    fn error_code(error: anyhow::Error) -> String {
        CommandError::from(error).code
    }

    fn result(email: &str, group: &str) -> InspectResult {
        InspectResult {
            auth_index: format!("auth-{email}"),
            name: email.into(),
            provider: "codex".into(),
            email: email.into(),
            account_id: format!("account-{email}"),
            source: "file".into(),
            path: format!("C:/auth/{email}.json"),
            size: 1,
            modtime: "2026-08-01T00:00:00Z".into(),
            status: "ready".into(),
            status_message: "ready".into(),
            disabled: false,
            unavailable: false,
            account_type: None,
            plan_type: None,
            account: None,
            last_refresh: None,
            expires_at: None,
            group: group.into(),
            used_percent: None,
            primary_used_percent: None,
            primary_reset_at: None,
            secondary_used_percent: None,
            secondary_reset_at: None,
            reason: group.into(),
            status_code: None,
            refresh_status: None,
            refresh_message: None,
            error_type: None,
            error_code: None,
            diagnostic_message: None,
            raw_response: None,
        }
    }
}

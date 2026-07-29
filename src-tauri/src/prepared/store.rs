use super::io::{configure_spool_directory, spool_directory};
use super::types::{PreparedKind, PreparedTask};
use crate::DomainError;
use anyhow::Result;
use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const PREPARED_TASK_TTL: Duration = Duration::from_secs(10 * 60);
const MAX_PREPARED_TASKS: usize = 4;
static PREPARED_ID_NONCE: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct PreparedTaskManager {
    inner: Arc<Mutex<PreparedTaskStore>>,
}

#[derive(Default)]
struct PreparedTaskStore {
    entries: BTreeMap<String, PreparedTaskEntry>,
    order: VecDeque<String>,
}

struct PreparedTaskEntry {
    task: PreparedTask,
    created_at: Instant,
}

impl Default for PreparedTaskManager {
    fn default() -> Self {
        Self::new(std::env::temp_dir().join("sub2api-forge").join("prepared"))
    }
}

impl PreparedTaskManager {
    pub fn new(directory: PathBuf) -> Self {
        configure_spool_directory(directory);
        cleanup_stale_spools();
        Self {
            inner: Arc::new(Mutex::new(PreparedTaskStore::default())),
        }
    }

    pub(crate) fn insert(&self, mut task: PreparedTask, task_id: &str) -> Result<String> {
        let id = prepared_id(task_id, task.fingerprint);
        task.id = id.clone();
        let mut store = self.store();
        prune_store(&mut store);
        store.order.push_back(id.clone());
        store.entries.insert(
            id.clone(),
            PreparedTaskEntry {
                task,
                created_at: Instant::now(),
            },
        );
        prune_store(&mut store);
        Ok(id)
    }

    pub(crate) fn get(
        &self,
        id: &str,
        kind: PreparedKind,
        fingerprint: u64,
    ) -> Result<PreparedTask> {
        let mut store = self.store();
        prune_store(&mut store);
        let entry = store.entries.get(id).ok_or_else(prepared_task_expired)?;
        validate_prepared(&entry.task, kind, fingerprint)?;
        Ok(entry.task.clone())
    }

    pub(crate) fn take(
        &self,
        id: &str,
        kind: PreparedKind,
        fingerprint: u64,
    ) -> Result<PreparedTask> {
        let mut store = self.store();
        prune_store(&mut store);
        let entry = store.entries.remove(id).ok_or_else(prepared_task_expired)?;
        store.order.retain(|item| item != id);
        if let Err(error) = validate_prepared(&entry.task, kind, fingerprint) {
            entry.task.cleanup();
            return Err(error);
        }
        Ok(entry.task)
    }

    fn store(&self) -> MutexGuard<'_, PreparedTaskStore> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Drop for PreparedTaskStore {
    fn drop(&mut self) {
        for entry in self.entries.values() {
            entry.task.cleanup();
        }
    }
}

fn prepared_task_expired() -> DomainError {
    DomainError::not_found("prepared_task_expired", "预处理数据已失效，请重新执行预检")
}

fn validate_prepared(task: &PreparedTask, kind: PreparedKind, fingerprint: u64) -> Result<()> {
    if task.kind != kind || task.fingerprint != fingerprint {
        return Err(DomainError::conflict(
            "prepared_source_mismatch",
            "预处理数据与当前来源不匹配，请重新执行预检",
        )
        .into());
    }
    if !task.spool_path.is_file() {
        return Err(DomainError::not_found(
            "prepared_cache_missing",
            "预处理缓存文件已不存在，请重新执行预检",
        )
        .into());
    }
    Ok(())
}

fn prepared_id(task_id: &str, fingerprint: u64) -> String {
    let nonce = PREPARED_ID_NONCE.fetch_add(1, Ordering::Relaxed);
    format!("prepared-{task_id}-{fingerprint:016x}-{nonce}")
}

fn prune_store(store: &mut PreparedTaskStore) {
    let expired = store
        .entries
        .iter()
        .filter_map(|(id, entry)| {
            (entry.created_at.elapsed() >= PREPARED_TASK_TTL).then_some(id.clone())
        })
        .collect::<Vec<_>>();
    for id in expired {
        if let Some(entry) = store.entries.remove(&id) {
            entry.task.cleanup();
        }
        store.order.retain(|item| item != &id);
    }
    while store.entries.len() > MAX_PREPARED_TASKS {
        let Some(id) = store.order.pop_front() else {
            break;
        };
        if let Some(entry) = store.entries.remove(&id) {
            entry.task.cleanup();
        }
    }
}

fn cleanup_stale_spools() {
    let Ok(entries) = fs::read_dir(spool_directory()) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let stale = entry
            .metadata()
            .ok()
            .and_then(|metadata| metadata.modified().ok())
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age >= PREPARED_TASK_TTL);
        if stale
            && path
                .extension()
                .is_some_and(|extension| extension == "s2fcache" || extension == "ndjson")
        {
            let _ = fs::remove_file(path);
        }
    }
}

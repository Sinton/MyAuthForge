use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct PersistedInspectResultMetadata {
    schema_version: u32,
    task_id: String,
    data_file: String,
    result_count: usize,
    counts: BTreeMap<String, usize>,
}

pub(super) fn result_metadata_path(data_path: &Path) -> PathBuf {
    data_path.with_extension("meta.json")
}

pub(super) fn cleanup_stale_files(directory: &Path) {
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

pub(super) fn write_result_metadata(task_id: &str, entry: &InspectResultEntry) -> Result<()> {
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

pub(super) fn restore_completed_entries(directory: &Path) -> InspectResultStore {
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

pub(super) fn ensure_index_loaded(entry: &mut InspectResultEntry) -> Result<()> {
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

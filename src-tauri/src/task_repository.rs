use crate::TaskSnapshot;
use anyhow::Result;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const TASK_REPOSITORY_SCHEMA_VERSION: u32 = 1;

#[derive(Clone)]
pub(crate) struct TaskRepository {
    path: Arc<PathBuf>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct PersistedTasks {
    schema_version: u32,
    tasks: Vec<TaskSnapshot>,
}

impl TaskRepository {
    pub(crate) fn new(path: PathBuf) -> Self {
        Self {
            path: Arc::new(path),
        }
    }

    pub(crate) fn load(&self) -> Result<Vec<TaskSnapshot>> {
        recover_interrupted_write(&self.path)?;
        if !self.path.is_file() {
            return Ok(Vec::new());
        }
        let content = fs::read_to_string(self.path.as_ref())?;
        let persisted = match serde_json::from_str::<PersistedTasks>(&content) {
            Ok(value) if value.schema_version == TASK_REPOSITORY_SCHEMA_VERSION => value,
            Ok(_) | Err(_) => {
                quarantine_invalid_repository(&self.path);
                return Ok(Vec::new());
            }
        };
        Ok(persisted.tasks)
    }

    pub(crate) fn save(&self, tasks: Vec<TaskSnapshot>) -> Result<()> {
        let parent = self.path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;
        let staging = staging_path(&self.path);
        let payload = serde_json::to_vec_pretty(&PersistedTasks {
            schema_version: TASK_REPOSITORY_SCHEMA_VERSION,
            tasks,
        })?;
        let mut file = secure_create(&staging)?;
        file.write_all(&payload)?;
        file.sync_all()?;
        replace_file(&staging, &self.path)?;
        Ok(())
    }
}

fn secure_create(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    Ok(options.open(path)?)
}

fn staging_path(path: &Path) -> PathBuf {
    path.with_extension("json.tmp")
}

fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("json.bak")
}

fn recover_interrupted_write(path: &Path) -> Result<()> {
    let staging = staging_path(path);
    let backup = backup_path(path);
    if path.exists() {
        let _ = fs::remove_file(staging);
        let _ = fs::remove_file(backup);
    } else if staging.is_file() {
        fs::rename(staging, path)?;
        let _ = fs::remove_file(backup);
    } else if backup.is_file() {
        fs::rename(backup, path)?;
    }
    Ok(())
}

fn replace_file(staging: &Path, target: &Path) -> Result<()> {
    let backup = backup_path(target);
    let _ = fs::remove_file(&backup);
    if target.exists() {
        fs::rename(target, &backup)?;
    }
    if let Err(error) = fs::rename(staging, target) {
        if backup.exists() && !target.exists() {
            let _ = fs::rename(&backup, target);
        }
        return Err(error.into());
    }
    let _ = fs::remove_file(backup);
    Ok(())
}

fn quarantine_invalid_repository(path: &Path) {
    let invalid = path.with_extension("invalid.json");
    let _ = fs::remove_file(&invalid);
    let _ = fs::rename(path, invalid);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TaskKind, TaskPerformanceMetrics, TaskStatus};
    use std::collections::BTreeMap;

    #[test]
    fn restores_backup_after_interrupted_repository_replace() {
        let root = std::env::temp_dir().join(format!(
            "sub2api-forge-task-repository-backup-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("tasks.json");
        let repository = TaskRepository::new(path.clone());
        repository.save(vec![snapshot("persisted-task")]).unwrap();
        fs::rename(&path, backup_path(&path)).unwrap();

        let restored = repository.load().unwrap();
        assert_eq!(restored.len(), 1);
        assert_eq!(restored[0].task_id, "persisted-task");
        assert!(path.is_file());
        assert!(!backup_path(&path).exists());
        let _ = fs::remove_dir_all(root);
    }

    fn snapshot(task_id: &str) -> TaskSnapshot {
        TaskSnapshot {
            task_id: task_id.into(),
            kind: TaskKind::Convert,
            status: TaskStatus::Completed,
            phase: "completed".into(),
            processed: 1,
            total: 1,
            counts: BTreeMap::new(),
            message: "任务已完成".into(),
            started_at: "2026-08-01T00:00:00Z".into(),
            updated_at: "2026-08-01T00:00:01Z".into(),
            performance: TaskPerformanceMetrics::default(),
            outcome: None,
        }
    }
}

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

fn recover_interrupted_write(path: &Path) -> Result<()> {
    let staging = staging_path(path);
    if !path.exists() && staging.is_file() {
        fs::rename(staging, path)?;
    } else if staging.exists() {
        let _ = fs::remove_file(staging);
    }
    Ok(())
}

fn replace_file(staging: &Path, target: &Path) -> Result<()> {
    if target.exists() {
        fs::remove_file(target)?;
    }
    fs::rename(staging, target)?;
    Ok(())
}

fn quarantine_invalid_repository(path: &Path) {
    let invalid = path.with_extension("invalid.json");
    let _ = fs::remove_file(&invalid);
    let _ = fs::rename(path, invalid);
}

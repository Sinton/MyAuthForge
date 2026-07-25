use crate::filesystem::ensure_parent_dir;
use crate::DomainError;
use anyhow::Result;
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TRANSACTION_NONCE: AtomicU64 = AtomicU64::new(1);

pub(crate) struct WriteTransaction {
    label: String,
    entries: Vec<WriteEntry>,
    targets: BTreeSet<String>,
    committed: bool,
}

struct WriteEntry {
    target: PathBuf,
    staged: PathBuf,
    backup: Option<PathBuf>,
    installed: bool,
}

impl WriteTransaction {
    pub(crate) fn new(label: impl Into<String>) -> Self {
        Self {
            label: sanitize_label(&label.into()),
            entries: Vec::new(),
            targets: BTreeSet::new(),
            committed: false,
        }
    }

    pub(crate) fn stage_file(&mut self, target: &Path) -> Result<File> {
        validate_target(target)?;
        let key = normalized_path_key(target)?;
        if !self.targets.insert(key) {
            return Err(DomainError::conflict(
                "duplicate_transaction_target",
                format!("同一写入事务包含重复目标路径: {}", target.display()),
            )
            .into());
        }
        ensure_parent_dir(target)?;
        let staged = sibling_path(target, &self.label, "tmp");
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staged)
            .map_err(|error| {
                DomainError::io(
                    "staging_file_create_failed",
                    format!("无法创建临时输出文件: {}", staged.display()),
                )
                .with_source(error)
            })?;
        self.entries.push(WriteEntry {
            target: target.to_path_buf(),
            staged,
            backup: None,
            installed: false,
        });
        Ok(file)
    }

    pub(crate) fn stage_bytes(&mut self, target: &Path, bytes: &[u8]) -> Result<()> {
        use std::io::Write;
        let mut file = self.stage_file(target)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    }

    pub(crate) fn commit(mut self) -> Result<()> {
        for entry in &self.entries {
            if !entry.staged.is_file() {
                return Err(DomainError::not_found(
                    "staging_file_missing",
                    format!("临时输出文件不存在: {}", entry.staged.display()),
                )
                .into());
            }
        }

        for index in 0..self.entries.len() {
            if let Err(error) = self.install_entry(index) {
                self.rollback();
                return Err(error);
            }
        }

        self.committed = true;
        for entry in &mut self.entries {
            if let Some(backup) = entry.backup.take() {
                let _ = fs::remove_file(backup);
            }
        }
        Ok(())
    }

    fn install_entry(&mut self, index: usize) -> Result<()> {
        let entry = &mut self.entries[index];
        if entry.target.exists() {
            if entry.target.is_dir() {
                return Err(DomainError::conflict(
                    "output_target_is_directory",
                    format!("输出目标是目录，不能覆盖: {}", entry.target.display()),
                )
                .into());
            }
            let backup = sibling_path(&entry.target, &self.label, "bak");
            fs::rename(&entry.target, &backup).map_err(|error| {
                DomainError::io(
                    "output_backup_failed",
                    format!(
                        "无法备份已有输出文件: {} -> {}",
                        entry.target.display(),
                        backup.display()
                    ),
                )
                .with_source(error)
            })?;
            entry.backup = Some(backup);
        }
        fs::rename(&entry.staged, &entry.target).map_err(|error| {
            DomainError::io(
                "output_commit_failed",
                format!(
                    "无法提交输出文件: {} -> {}",
                    entry.staged.display(),
                    entry.target.display()
                ),
            )
            .with_source(error)
        })?;
        entry.installed = true;
        Ok(())
    }

    fn rollback(&mut self) {
        for entry in self.entries.iter_mut().rev() {
            if entry.installed {
                let _ = fs::remove_file(&entry.target);
                entry.installed = false;
            }
            if let Some(backup) = entry.backup.take() {
                let _ = fs::rename(backup, &entry.target);
            }
            let _ = fs::remove_file(&entry.staged);
        }
    }
}

impl Drop for WriteTransaction {
    fn drop(&mut self) {
        if !self.committed {
            self.rollback();
        }
    }
}

fn validate_target(target: &Path) -> Result<()> {
    if target.as_os_str().is_empty() {
        return Err(DomainError::validation("output_path_required", "输出路径不能为空").into());
    }
    if target.exists() && target.is_dir() {
        return Err(DomainError::validation(
            "output_path_is_directory",
            format!("输出目标是目录: {}", target.display()),
        )
        .into());
    }
    if target.file_name().is_none() {
        return Err(DomainError::validation(
            "output_filename_required",
            format!("输出路径必须包含文件名: {}", target.display()),
        )
        .into());
    }
    Ok(())
}

fn normalized_path_key(path: &Path) -> Result<String> {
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

fn sibling_path(target: &Path, label: &str, suffix: &str) -> PathBuf {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    let name = target
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("output.json");
    loop {
        let nonce = TRANSACTION_NONCE.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".{name}.{label}.{nonce}.{suffix}"));
        if !candidate.exists() {
            return candidate;
        }
    }
}

fn sanitize_label(value: &str) -> String {
    let label = value
        .chars()
        .filter(|value| value.is_ascii_alphanumeric() || matches!(value, '-' | '_'))
        .take(32)
        .collect::<String>();
    if label.is_empty() {
        "task".into()
    } else {
        label
    }
}

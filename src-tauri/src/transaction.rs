use crate::filesystem::ensure_parent_dir;
use crate::DomainError;
use anyhow::Result;
use fs2::FileExt;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

static TRANSACTION_NONCE: AtomicU64 = AtomicU64::new(1);
static OUTPUT_LOCK_DIRECTORY: OnceLock<PathBuf> = OnceLock::new();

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
    _target_lock: TargetLock,
}

struct TargetLock {
    file: File,
}

pub(crate) fn configure_output_lock_directory(directory: PathBuf) {
    let _ = OUTPUT_LOCK_DIRECTORY.set(directory);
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
        let target_lock = TargetLock::acquire(target)?;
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
            _target_lock: target_lock,
        });
        Ok(file)
    }

    pub(crate) fn stage_bytes(&mut self, target: &Path, bytes: &[u8]) -> Result<()> {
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

impl TargetLock {
    fn acquire(target: &Path) -> Result<Self> {
        let directory = output_lock_directory();
        fs::create_dir_all(&directory).map_err(|error| {
            DomainError::io(
                "output_lock_directory_create_failed",
                format!("无法创建输出锁目录: {}", directory.display()),
            )
            .with_source(error)
        })?;
        let lock_path = directory.join(format!("{}.lock", output_lock_key(target)?));
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .map_err(|error| {
                DomainError::io(
                    "output_lock_open_failed",
                    format!("无法打开输出锁: {}", lock_path.display()),
                )
                .with_source(error)
            })?;
        FileExt::try_lock_exclusive(&file).map_err(|error| {
            DomainError::conflict(
                "output_target_locked",
                format!("输出目标正在被另一个任务使用: {}", target.display()),
            )
            .with_source(error)
        })?;
        file.set_len(0)?;
        writeln!(
            file,
            "pid={}\ntarget={}",
            std::process::id(),
            target.display()
        )?;
        file.sync_data()?;
        Ok(Self { file })
    }
}

impl Drop for TargetLock {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.file);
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

fn output_lock_directory() -> PathBuf {
    OUTPUT_LOCK_DIRECTORY.get().cloned().unwrap_or_else(|| {
        std::env::temp_dir()
            .join("sub2api-forge")
            .join("output-locks")
    })
}

fn output_lock_key(path: &Path) -> Result<String> {
    let digest = Sha256::digest(normalized_path_key(path)?.as_bytes());
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CommandError;

    fn test_target(name: &str) -> PathBuf {
        let nonce = TRANSACTION_NONCE.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir()
            .join(format!(
                "sub2api-transaction-lock-test-{}-{nonce}",
                std::process::id()
            ))
            .join(name)
    }

    #[test]
    fn rejects_a_second_transaction_for_the_same_target() {
        let target = test_target("same-target.json");
        let mut first = WriteTransaction::new("first");
        first.stage_bytes(&target, b"first").unwrap();

        let mut second = WriteTransaction::new("second");
        let error: CommandError = second.stage_bytes(&target, b"second").unwrap_err().into();

        assert_eq!(error.code, "output_target_locked");
        drop(first);
        let _ = fs::remove_dir_all(target.parent().unwrap());
    }

    #[test]
    fn releases_the_target_lock_when_the_transaction_is_dropped() {
        let target = test_target("released-target.json");
        {
            let mut first = WriteTransaction::new("first");
            first.stage_bytes(&target, b"first").unwrap();
        }

        let mut second = WriteTransaction::new("second");
        second.stage_bytes(&target, b"second").unwrap();
        second.commit().unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"second");
        let _ = fs::remove_dir_all(target.parent().unwrap());
    }

    #[test]
    fn allows_different_targets_to_be_staged_concurrently() {
        let first_target = test_target("first-target.json");
        let second_target = first_target.with_file_name("second-target.json");
        let mut first = WriteTransaction::new("first");
        let mut second = WriteTransaction::new("second");

        first.stage_bytes(&first_target, b"first").unwrap();
        second.stage_bytes(&second_target, b"second").unwrap();
        first.commit().unwrap();
        second.commit().unwrap();

        assert_eq!(fs::read(&first_target).unwrap(), b"first");
        assert_eq!(fs::read(&second_target).unwrap(), b"second");
        let _ = fs::remove_dir_all(first_target.parent().unwrap());
    }
}

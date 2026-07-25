use crate::DomainError;
use anyhow::Result;
use serde_json::Value;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

static SPOOL_NONCE: AtomicU64 = AtomicU64::new(1);
static SPOOL_DIRECTORY: OnceLock<PathBuf> = OnceLock::new();

pub(super) fn spool_directory() -> PathBuf {
    SPOOL_DIRECTORY
        .get()
        .cloned()
        .unwrap_or_else(|| std::env::temp_dir().join("sub2api-forge").join("prepared"))
}

pub(super) fn configure_spool_directory(directory: PathBuf) {
    let _ = SPOOL_DIRECTORY.set(directory);
}

pub(super) fn create_spool_path(prefix: &str, fingerprint: u64) -> Result<PathBuf> {
    let directory = spool_directory();
    fs::create_dir_all(&directory)?;
    let nonce = SPOOL_NONCE.fetch_add(1, Ordering::Relaxed);
    Ok(directory.join(format!(
        "{prefix}-{:016x}-{}-{nonce}.ndjson",
        fingerprint,
        std::process::id()
    )))
}

pub(super) fn open_spool(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).map_err(|error| {
        DomainError::io(
            "prepared_cache_create_failed",
            format!("无法创建预处理缓存: {}", path.display()),
        )
        .with_source(error)
        .into()
    })
}

pub(super) fn write_spool_value(writer: &mut BufWriter<File>, value: &Value) -> Result<()> {
    serde_json::to_writer(&mut *writer, value)?;
    writer.write_all(b"\n")?;
    Ok(())
}

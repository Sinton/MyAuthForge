use crate::DomainError;
use anyhow::Result;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use base64::Engine;
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use serde_json::Value;
use std::fmt::{Debug, Formatter};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use zeroize::Zeroize;

static SPOOL_NONCE: AtomicU64 = AtomicU64::new(1);
static SPOOL_DIRECTORY: OnceLock<PathBuf> = OnceLock::new();
const SPOOL_HEADER: &str = "S2F-ENCRYPTED-SPOOL-V1";
const NONCE_BYTES: usize = 24;
const MAX_ENCRYPTED_LINE_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone)]
pub(super) struct SpoolCipher {
    key: Arc<SpoolKey>,
}

struct SpoolKey([u8; 32]);

impl Drop for SpoolKey {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl Debug for SpoolCipher {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("SpoolCipher([redacted])")
    }
}

pub(super) struct EncryptedSpoolWriter {
    writer: BufWriter<File>,
    cipher: SpoolCipher,
    record_index: u64,
}

impl EncryptedSpoolWriter {
    pub(super) fn create(path: &Path) -> Result<Self> {
        let key = XChaCha20Poly1305::generate_key(&mut OsRng);
        let cipher = SpoolCipher {
            key: Arc::new(SpoolKey(key.into())),
        };
        let mut writer = BufWriter::new(open_spool(path)?);
        writer.write_all(SPOOL_HEADER.as_bytes())?;
        writer.write_all(b"\n")?;
        Ok(Self {
            writer,
            cipher,
            record_index: 0,
        })
    }

    pub(super) fn write_value(&mut self, value: &Value) -> Result<()> {
        let plaintext = serde_json::to_vec(value)?;
        let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
        let ciphertext = self
            .cipher
            .algorithm()
            .encrypt(
                &nonce,
                Payload {
                    msg: &plaintext,
                    aad: &record_aad(self.record_index),
                },
            )
            .map_err(|error| {
                DomainError::internal(
                    "prepared_cache_encrypt_failed",
                    format!("无法加密预处理账号数据: {error:?}"),
                )
            })?;
        let mut encoded = Vec::with_capacity(NONCE_BYTES + ciphertext.len());
        encoded.extend_from_slice(&nonce);
        encoded.extend_from_slice(&ciphertext);
        let line = STANDARD_NO_PAD.encode(encoded);
        self.writer.write_all(line.as_bytes())?;
        self.writer.write_all(b"\n")?;
        self.record_index += 1;
        Ok(())
    }

    pub(super) fn finish(mut self) -> Result<SpoolCipher> {
        self.writer.flush()?;
        self.writer.get_ref().sync_all()?;
        Ok(self.cipher.clone())
    }
}

impl SpoolCipher {
    fn algorithm(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new(Key::from_slice(&self.key.0))
    }
}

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
        "{prefix}-{:016x}-{}-{nonce}.s2fcache",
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

pub(super) fn for_each_spool_value<F>(
    path: &Path,
    cipher: &SpoolCipher,
    mut handler: F,
) -> Result<usize>
where
    F: FnMut(usize, Value) -> Result<()>,
{
    let file = File::open(path).map_err(|error| {
        DomainError::io(
            "prepared_cache_read_failed",
            format!("无法读取预处理数据: {}", path.display()),
        )
        .with_source(error)
    })?;
    let mut reader = BufReader::new(file);
    let mut header = String::new();
    reader.read_line(&mut header)?;
    if header.trim_end() != SPOOL_HEADER {
        return Err(DomainError::internal(
            "prepared_cache_version_invalid",
            "预处理缓存格式或版本无效",
        )
        .into());
    }

    let mut line = String::new();
    let mut record_index = 0u64;
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        let encoded = line.trim_end();
        if encoded.is_empty() {
            continue;
        }
        if encoded.len() > MAX_ENCRYPTED_LINE_BYTES {
            return Err(DomainError::validation(
                "prepared_cache_record_too_large",
                format!("预处理缓存第 {} 条超过安全上限", record_index + 1),
            )
            .into());
        }
        let encrypted = STANDARD_NO_PAD.decode(encoded).map_err(|error| {
            DomainError::internal(
                "prepared_cache_corrupted",
                format!("预处理账号数据损坏: 第 {} 条", record_index + 1),
            )
            .with_source(error)
        })?;
        if encrypted.len() <= NONCE_BYTES {
            return Err(DomainError::internal(
                "prepared_cache_corrupted",
                format!("预处理账号数据损坏: 第 {} 条", record_index + 1),
            )
            .into());
        }
        let (nonce, ciphertext) = encrypted.split_at(NONCE_BYTES);
        let plaintext = cipher
            .algorithm()
            .decrypt(
                XNonce::from_slice(nonce),
                Payload {
                    msg: ciphertext,
                    aad: &record_aad(record_index),
                },
            )
            .map_err(|error| {
                DomainError::internal(
                    "prepared_cache_decrypt_failed",
                    format!(
                        "预处理账号数据校验失败: 第 {} 条 ({error:?})",
                        record_index + 1
                    ),
                )
            })?;
        let account = serde_json::from_slice(&plaintext).map_err(|error| {
            DomainError::internal(
                "prepared_cache_corrupted",
                format!("预处理账号数据损坏: 第 {} 条", record_index + 1),
            )
            .with_source(error)
        })?;
        handler(record_index as usize, account)?;
        record_index += 1;
    }
    Ok(record_index as usize)
}

fn record_aad(index: u64) -> [u8; 8] {
    index.to_le_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_NONCE: AtomicU64 = AtomicU64::new(1);

    #[test]
    fn encrypted_spool_round_trips_without_plaintext_tokens() {
        let path = test_path("round-trip");
        let secret = "refresh-token-must-not-appear-on-disk";
        let mut writer = EncryptedSpoolWriter::create(&path).unwrap();
        writer
            .write_value(&json!({"email": "first@example.com", "refresh_token": secret}))
            .unwrap();
        writer
            .write_value(&json!({"email": "second@example.com", "access_token": "access-secret"}))
            .unwrap();
        let cipher = writer.finish().unwrap();

        let stored = fs::read_to_string(&path).unwrap();
        assert!(stored.starts_with(SPOOL_HEADER));
        assert!(!stored.contains(secret));
        assert!(!stored.contains("access-secret"));
        assert!(!stored.contains("first@example.com"));

        let mut values = Vec::new();
        let count = for_each_spool_value(&path, &cipher, |_, value| {
            values.push(value);
            Ok(())
        })
        .unwrap();
        assert_eq!(count, 2);
        assert_eq!(values[0]["refresh_token"], secret);
        assert_eq!(values[1]["email"], "second@example.com");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn encrypted_spool_rejects_tampering() {
        let path = test_path("tamper");
        let mut writer = EncryptedSpoolWriter::create(&path).unwrap();
        writer
            .write_value(&json!({"email": "person@example.com"}))
            .unwrap();
        let cipher = writer.finish().unwrap();

        let mut lines = fs::read_to_string(&path)
            .unwrap()
            .lines()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        let mut encrypted = STANDARD_NO_PAD.decode(&lines[1]).unwrap();
        *encrypted.last_mut().unwrap() ^= 1;
        lines[1] = STANDARD_NO_PAD.encode(encrypted);
        fs::write(&path, format!("{}\n", lines.join("\n"))).unwrap();

        let error = for_each_spool_value(&path, &cipher, |_, _| Ok(())).unwrap_err();
        assert!(error.to_string().contains("校验失败"));
        let _ = fs::remove_file(path);
    }

    fn test_path(label: &str) -> PathBuf {
        let nonce = TEST_NONCE.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "sub2api-forge-{label}-{}-{nonce}.s2fcache",
            std::process::id()
        ))
    }
}

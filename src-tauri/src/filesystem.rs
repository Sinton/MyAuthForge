use crate::token_utils::str_field;
use anyhow::{anyhow, Result};
use chrono::Utc;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub(crate) fn collect_json_files(input_paths: &[String], recursive: bool) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut seen = BTreeSet::new();
    for input in input_paths.iter().filter(|input| !input.trim().is_empty()) {
        let path = PathBuf::from(input);
        if !path.exists() {
            return Err(anyhow!("路径不存在: {input}"));
        }
        let candidates = if path.is_dir() {
            walk_path(&path, recursive)?
        } else {
            vec![path]
        };
        for candidate in candidates
            .into_iter()
            .filter(|p| p.is_file() && is_json_file(p))
        {
            let key = candidate.canonicalize().unwrap_or(candidate.clone());
            if seen.insert(key.clone()) {
                files.push(key);
            }
        }
    }
    Ok(files)
}

pub(crate) fn walk_path(input: &Path, recursive: bool) -> Result<Vec<PathBuf>> {
    if recursive {
        Ok(WalkDir::new(input)
            .into_iter()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path().to_path_buf())
            .collect())
    } else {
        Ok(fs::read_dir(input)?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .collect())
    }
}

pub(crate) fn read_input_json(
    input_path: Option<&str>,
    json_content: Option<&str>,
) -> Result<String> {
    if let Some(content) = json_content.filter(|value| !value.trim().is_empty()) {
        return Ok(content.to_string());
    }
    let path = input_path
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| anyhow!("需要提供文件路径或 JSON 内容"))?;
    Ok(fs::read_to_string(path)?)
}

pub(crate) fn is_json_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.eq_ignore_ascii_case("json"))
        .unwrap_or(false)
}

pub(crate) fn path_label(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| path.display().to_string())
}

pub(crate) fn email_hint_from_path(path: &Path) -> Option<String> {
    let raw = path.file_name()?.to_str()?;
    let mut stem = raw.to_string();
    if stem.to_ascii_lowercase().ends_with(".json") {
        stem.truncate(stem.len().saturating_sub(5));
    }
    let candidate = stem
        .split(|ch: char| ch.is_whitespace() || matches!(ch, '/' | '\\' | '|' | ',' | ';'))
        .find(|part| part.contains('@'))?
        .trim_matches(|ch: char| {
            matches!(
                ch,
                '<' | '>' | '(' | ')' | '[' | ']' | '{' | '}' | '"' | '\''
            )
        })
        .to_string();
    normalize_email_hint(candidate)
}

pub(crate) fn normalize_email_hint(mut candidate: String) -> Option<String> {
    for suffix in [
        ".k12",
        ".plus",
        ".pro",
        ".team",
        ".free",
        ".enterprise",
        ".codex",
        ".openai",
    ] {
        if candidate.to_ascii_lowercase().ends_with(suffix) {
            let next_len = candidate.len().saturating_sub(suffix.len());
            candidate.truncate(next_len);
            break;
        }
    }
    let at_index = candidate.find('@')?;
    if at_index == 0 || at_index + 1 >= candidate.len() || !candidate[at_index + 1..].contains('.')
    {
        return None;
    }
    Some(candidate)
}

pub(crate) fn token_email_hint(path: &Path) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let value: Value = serde_json::from_str(&content).ok()?;
    str_field(&value, "email").or_else(|| email_hint_from_path(path))
}

pub(crate) fn ensure_parent_dir(path: &Path) -> Result<()> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

pub(crate) fn unique_trash_destination(trash_dir: &Path, source: &Path) -> PathBuf {
    let file_name = source
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("auth.json");
    let mut destination = trash_dir.join(file_name);
    if !destination.exists() {
        return destination;
    }

    let stem = source
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("auth");
    let extension = source
        .extension()
        .and_then(|name| name.to_str())
        .unwrap_or("json");
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ");
    let mut index = 1usize;
    loop {
        destination = trash_dir.join(format!("{stem}-trashed-{stamp}-{index}.{extension}"));
        if !destination.exists() {
            return destination;
        }
        index += 1;
    }
}

pub(crate) fn safe_file_name(value: &str) -> String {
    value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '@' | '.' | '_' | '-') {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

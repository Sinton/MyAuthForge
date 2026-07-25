use super::candidates::{candidate, OutputPathCandidate};
use super::split::split_output_path_candidates;
use crate::conversion::effective_chunk_size;
use crate::{ConvertRequest, DomainError};
use anyhow::Result;
use std::path::PathBuf;

pub(crate) fn convert_output_candidates_for_count(
    request: &ConvertRequest,
    accounts_len: usize,
) -> Result<Vec<OutputPathCandidate>> {
    let mut candidates = Vec::new();
    let main_output = request
        .output_path
        .as_ref()
        .filter(|path| !path.trim().is_empty())
        .map(PathBuf::from);
    let split_requested = request.chunk_size.is_some();

    if !split_requested {
        if let Some(path) = &main_output {
            candidates.push(candidate(path.clone(), "Sub2API 主输出文件"));
        }
        return Ok(candidates);
    }

    let prefix = request
        .output_prefix
        .as_ref()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| main_output.as_ref().map(|path| path.with_extension("")))
        .ok_or_else(|| {
            DomainError::validation("chunk_output_path_required", "分片输出需要选择输出文件位置")
        })?;
    if accounts_len > 0 {
        candidates.extend(split_output_path_candidates(
            prefix,
            accounts_len,
            effective_chunk_size(request.chunk_size),
            "Sub2API 分片文件",
        ));
    }

    Ok(candidates)
}

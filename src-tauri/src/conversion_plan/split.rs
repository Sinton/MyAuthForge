use super::candidates::{candidate, OutputPathCandidate};
use std::path::PathBuf;

pub(crate) fn split_output_path_candidates(
    prefix: PathBuf,
    accounts_len: usize,
    chunk_size: usize,
    source: &str,
) -> Vec<OutputPathCandidate> {
    if accounts_len == 0 || chunk_size == 0 {
        return Vec::new();
    }
    let part_count = accounts_len.div_ceil(chunk_size);
    (1..=part_count)
        .map(|part_no| {
            candidate(
                PathBuf::from(format!("{}-part{:02}.json", prefix.display(), part_no)),
                source,
            )
        })
        .collect()
}

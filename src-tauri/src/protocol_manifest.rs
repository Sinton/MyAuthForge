use crate::events::{
    AUTH_REGISTRY_PROGRESS_EVENT, CONVERT_PROGRESS_EVENT, INSPECT_PROGRESS_EVENT,
    INSPECT_RESULT_BATCH_EVENT, PREFLIGHT_PROGRESS_EVENT, PREVIEW_PROGRESS_EVENT,
    REVERSE_PROGRESS_EVENT, SPLIT_PROGRESS_EVENT,
};
use crate::tasks::TASK_UPDATED_EVENT;
use serde::Serialize;
use ts_rs::TS;

pub(crate) const PROTOCOL_VERSION: u32 = 3;

const COMMAND_NAMES: &[&str] = &[
    "load_auth_directory",
    "move_auth_files_to_trash",
    "convert_to_sub2api",
    "check_output_conflicts",
    "sub2api_to_cpa",
    "split_sub2api",
    "preview_sub2api",
    "inspect_codex_accounts",
    "get_inspect_result_page",
    "preview_inspect_bulk_move",
    "move_inspect_results_to_trash",
    "cancel_task",
    "get_task_status",
    "list_tasks",
    "get_protocol_manifest",
];

#[derive(Debug, Clone, Serialize, TS)]
pub struct ProtocolManifest {
    pub version: u32,
    pub commands: Vec<String>,
    pub events: Vec<String>,
}

impl ProtocolManifest {
    pub(crate) fn current() -> Self {
        Self {
            version: PROTOCOL_VERSION,
            commands: COMMAND_NAMES.iter().map(ToString::to_string).collect(),
            events: [
                TASK_UPDATED_EVENT,
                AUTH_REGISTRY_PROGRESS_EVENT,
                INSPECT_PROGRESS_EVENT,
                INSPECT_RESULT_BATCH_EVENT,
                REVERSE_PROGRESS_EVENT,
                CONVERT_PROGRESS_EVENT,
                SPLIT_PROGRESS_EVENT,
                PREFLIGHT_PROGRESS_EVENT,
                PREVIEW_PROGRESS_EVENT,
            ]
            .into_iter()
            .map(ToString::to_string)
            .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_manifest_matches_tauri_command_functions() {
        let source = [
            include_str!("commands/auth.rs"),
            include_str!("commands/conversion.rs"),
            include_str!("commands/inspect.rs"),
            include_str!("commands/tasks.rs"),
        ]
        .join("\n");
        let discovered = source
            .split("#[tauri::command]")
            .skip(1)
            .filter_map(|chunk| chunk.split_once("fn ").map(|(_, rest)| rest))
            .filter_map(|rest| rest.split_once('(').map(|(name, _)| name.trim()))
            .collect::<Vec<_>>();

        assert_eq!(discovered, COMMAND_NAMES);
    }
}

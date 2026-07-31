mod auth;
mod auth_registry;
mod codex;
mod codex_classifier;
mod command_runner;
mod commands;
mod conversion;
mod conversion_plan;
mod errors;
mod events;
mod filesystem;
mod inspect_cache;
mod models;
mod output_writer;
mod prepared;
mod protocol;
#[doc(hidden)]
pub mod protocol_codegen;
mod protocol_manifest;
mod task_repository;
mod tasks;
mod token_utils;
mod transaction;

use commands::{
    cancel_task, check_output_conflicts, convert_to_sub2api, get_inspect_result_page,
    get_protocol_manifest, get_task_status, inspect_codex_accounts, list_tasks,
    load_auth_directory, move_auth_files_to_trash, move_inspect_results_to_trash,
    preview_inspect_bulk_move, preview_sub2api, split_sub2api, sub2api_to_cpa,
};
pub use errors::*;
pub use inspect_cache::InspectResultCache;
pub use models::*;
pub use prepared::PreparedTaskManager;
pub use protocol::*;
pub use protocol_manifest::ProtocolManifest;
pub use tasks::*;
use tauri::Manager;

const CODEX_USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
const CODEX_TOKEN_URL: &str = "https://auth.openai.com/oauth/token";
const CODEX_CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
const AUTH_CLAIM_KEY: &str = "https://api.openai.com/auth";
const DEFAULT_CHUNK_SIZE: usize = 300;
const MAX_CHUNK_SIZE: usize = 300;
const ACCESS_TOKEN_REFRESH_LEEWAY_SECS: i64 = 60;
const AUTH_REGISTRY_PARSE_CONCURRENCY: usize = 8;
const MAX_REVERSE_BATCH_SIZE: usize = 5000;
const MAX_IN_MEMORY_CONVERT_ACCOUNTS: usize = 1000;
const MAX_IN_MEMORY_REVERSE_FILES: usize = 1000;

#[cfg(test)]
mod tests;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let cache_root = app.path().app_cache_dir()?.join("runtime-cache-v1");
            std::fs::create_dir_all(&cache_root)?;
            transaction::configure_output_lock_directory(cache_root.join("output-locks"));
            app.manage(TaskManager::persistent(cache_root.join("tasks.json"))?);
            app.manage(PreparedTaskManager::new(cache_root.join("prepared")));
            app.manage(InspectResultCache::new(cache_root.join("inspect-results")));
            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            load_auth_directory,
            move_auth_files_to_trash,
            convert_to_sub2api,
            check_output_conflicts,
            sub2api_to_cpa,
            split_sub2api,
            preview_sub2api,
            inspect_codex_accounts,
            get_inspect_result_page,
            preview_inspect_bulk_move,
            move_inspect_results_to_trash,
            cancel_task,
            get_task_status,
            list_tasks,
            get_protocol_manifest,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

mod auth;
mod auth_registry;
mod codex;
mod codex_classifier;
mod commands;
mod conversion;
mod conversion_plan;
mod events;
mod filesystem;
mod models;
mod token_utils;

use commands::{
    check_output_conflicts, convert_to_sub2api, inspect_codex_accounts, load_auth_directory,
    move_auth_files_to_trash, preview_sub2api, split_sub2api, sub2api_to_cpa,
};
pub use models::*;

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
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            load_auth_directory,
            move_auth_files_to_trash,
            convert_to_sub2api,
            check_output_conflicts,
            sub2api_to_cpa,
            split_sub2api,
            preview_sub2api,
            inspect_codex_accounts,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

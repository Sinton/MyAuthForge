export const TAURI_COMMAND = {
  loadAuthDirectory: "load_auth_directory",
  inspectCodexAccounts: "inspect_codex_accounts",
  getInspectResultPage: "get_inspect_result_page",
  moveAuthFilesToTrash: "move_auth_files_to_trash",
  convertToSub2api: "convert_to_sub2api",
  checkOutputConflicts: "check_output_conflicts",
  sub2apiToCpa: "sub2api_to_cpa",
  splitSub2api: "split_sub2api",
  previewSub2api: "preview_sub2api",
  cancelTask: "cancel_task",
  getTaskStatus: "get_task_status",
  listTasks: "list_tasks",
} as const;

export const TAURI_EVENT = {
  taskUpdated: "task-updated",
  authRegistryProgress: "auth-registry-progress",
  inspectProgress: "inspect-progress",
  inspectResultBatch: "inspect-result-batch",
  reverseProgress: "reverse-progress",
  convertProgress: "convert-progress",
  splitProgress: "split-progress",
  preflightProgress: "preflight-progress",
  previewProgress: "preview-progress",
} as const;

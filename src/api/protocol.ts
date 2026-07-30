export const TAURI_COMMAND = {
  getProtocolManifest: "get_protocol_manifest",
  loadAuthDirectory: "load_auth_directory",
  inspectCodexAccounts: "inspect_codex_accounts",
  getInspectResultPage: "get_inspect_result_page",
  previewInspectBulkMove: "preview_inspect_bulk_move",
  moveInspectResultsToTrash: "move_inspect_results_to_trash",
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

export const PROTOCOL_VERSION = 3;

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

export function verifyProtocolManifest(manifest: { version: number; commands: string[]; events: string[] }) {
  if (manifest.version !== PROTOCOL_VERSION) {
    throw new Error(`桌面端协议版本不匹配：前端 ${PROTOCOL_VERSION}，后端 ${manifest.version}`);
  }
  assertSameNames("command", Object.values(TAURI_COMMAND), manifest.commands);
  assertSameNames("event", Object.values(TAURI_EVENT), manifest.events);
}

function assertSameNames(kind: string, expected: readonly string[], actual: readonly string[]) {
  const expectedSet = new Set(expected);
  const actualSet = new Set(actual);
  const missing = expected.filter((name) => !actualSet.has(name));
  const unexpected = actual.filter((name) => !expectedSet.has(name));
  if (missing.length || unexpected.length) {
    throw new Error(`${kind} 协议不一致；缺少：${missing.join(", ") || "无"}；多出：${unexpected.join(", ") || "无"}`);
  }
}

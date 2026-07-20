import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  ConvertRequest,
  ConvertSummary,
  InspectResultBatchEvent,
  InspectRequest,
  InspectSummary,
  OutputConflictRequest,
  OutputConflictSummary,
  PreviewSub2apiRequest,
  ReverseRequest,
  ReverseSummary,
  ScanRequest,
  ScanSummary,
  SplitRequest,
  SplitSummary,
  Sub2apiPreviewSummary,
  TaskProgressEvent,
  TrashMoveRequest,
  TrashMoveSummary,
} from "../types";

export const AUTH_REGISTRY_PROGRESS_EVENT = "auth-registry-progress";
export const INSPECT_PROGRESS_EVENT = "inspect-progress";
export const INSPECT_RESULT_BATCH_EVENT = "inspect-result-batch";
export const REVERSE_PROGRESS_EVENT = "reverse-progress";

export function scanDirectory(request: ScanRequest) {
  return invoke<ScanSummary>("scan_directory", { request });
}

export function loadAuthDirectory(request: ScanRequest) {
  return invoke<InspectSummary>("load_auth_directory", { request });
}

export function inspectCodexAccounts(request: InspectRequest) {
  return invoke<InspectSummary>("inspect_codex_accounts", { request });
}

export function listenAuthRegistryProgress(handler: (event: TaskProgressEvent) => void) {
  return listen<TaskProgressEvent>(AUTH_REGISTRY_PROGRESS_EVENT, (event) => handler(event.payload));
}

export function listenInspectProgress(handler: (event: TaskProgressEvent) => void) {
  return listen<TaskProgressEvent>(INSPECT_PROGRESS_EVENT, (event) => handler(event.payload));
}

export function listenInspectResultBatch(handler: (event: InspectResultBatchEvent) => void) {
  return listen<InspectResultBatchEvent>(INSPECT_RESULT_BATCH_EVENT, (event) => handler(event.payload));
}

export function listenReverseProgress(handler: (event: TaskProgressEvent) => void) {
  return listen<TaskProgressEvent>(REVERSE_PROGRESS_EVENT, (event) => handler(event.payload));
}

export function moveAuthFilesToTrash(request: TrashMoveRequest) {
  return invoke<TrashMoveSummary>("move_auth_files_to_trash", { request });
}

export function convertToSub2api(request: ConvertRequest) {
  return invoke<ConvertSummary>("convert_to_sub2api", { request });
}

export function checkOutputConflicts(request: OutputConflictRequest) {
  return invoke<OutputConflictSummary>("check_output_conflicts", { request });
}

export function sub2apiToCpa(request: ReverseRequest) {
  return invoke<ReverseSummary>("sub2api_to_cpa", { request });
}

export function splitSub2api(request: SplitRequest) {
  return invoke<SplitSummary>("split_sub2api", { request });
}

export function previewSub2api(request: PreviewSub2apiRequest) {
  return invoke<Sub2apiPreviewSummary>("preview_sub2api", { request });
}

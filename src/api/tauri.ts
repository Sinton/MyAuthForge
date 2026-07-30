import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { normalizeCommandError } from "./errors";
import { TAURI_COMMAND, TAURI_EVENT } from "./protocol";
import type {
  ConvertRequest,
  ConvertSummary,
  AuthRegistryRequest,
  InspectBulkMoveRequest,
  InspectBulkPreview,
  InspectBulkPreviewRequest,
  InspectResultBatchEvent,
  InspectResultPage,
  InspectResultPageRequest,
  InspectRequest,
  InspectSummary,
  OutputConflictRequest,
  OutputConflictSummary,
  PreviewSub2apiRequest,
  ProtocolManifest,
  ReverseRequest,
  ReverseSummary,
  SplitRequest,
  SplitSummary,
  Sub2apiPreviewSummary,
  TaskProgressEvent,
  TaskSnapshot,
  TrashMoveRequest,
  TrashMoveSummary,
} from "../types";

export function getProtocolManifest() {
  return invokeCommand<ProtocolManifest>(TAURI_COMMAND.getProtocolManifest, {});
}

export function loadAuthDirectory(request: AuthRegistryRequest) {
  return invokeCommand<InspectSummary>(TAURI_COMMAND.loadAuthDirectory, { request });
}

export function inspectCodexAccounts(request: InspectRequest) {
  return invokeCommand<InspectSummary>(TAURI_COMMAND.inspectCodexAccounts, { request });
}

export function getInspectResultPage(request: InspectResultPageRequest) {
  return invokeCommand<InspectResultPage>(TAURI_COMMAND.getInspectResultPage, { request });
}

export function previewInspectBulkMove(request: InspectBulkPreviewRequest) {
  return invokeCommand<InspectBulkPreview>(TAURI_COMMAND.previewInspectBulkMove, { request });
}

export function moveInspectResultsToTrash(request: InspectBulkMoveRequest) {
  return invokeCommand<TrashMoveSummary>(TAURI_COMMAND.moveInspectResultsToTrash, { request });
}

export function listenAuthRegistryProgress(handler: (event: TaskProgressEvent) => void) {
  return listen<TaskProgressEvent>(TAURI_EVENT.authRegistryProgress, (event) => handler(event.payload));
}

export function listenTaskUpdated(handler: (event: TaskSnapshot) => void) {
  return listen<TaskSnapshot>(TAURI_EVENT.taskUpdated, (event) => handler(event.payload));
}

export function listenInspectProgress(handler: (event: TaskProgressEvent) => void) {
  return listen<TaskProgressEvent>(TAURI_EVENT.inspectProgress, (event) => handler(event.payload));
}

export function listenInspectResultBatch(handler: (event: InspectResultBatchEvent) => void) {
  return listen<InspectResultBatchEvent>(TAURI_EVENT.inspectResultBatch, (event) => handler(event.payload));
}

export function listenReverseProgress(handler: (event: TaskProgressEvent) => void) {
  return listen<TaskProgressEvent>(TAURI_EVENT.reverseProgress, (event) => handler(event.payload));
}

export function listenConvertProgress(handler: (event: TaskProgressEvent) => void) {
  return listen<TaskProgressEvent>(TAURI_EVENT.convertProgress, (event) => handler(event.payload));
}

export function listenSplitProgress(handler: (event: TaskProgressEvent) => void) {
  return listen<TaskProgressEvent>(TAURI_EVENT.splitProgress, (event) => handler(event.payload));
}

export function listenPreflightProgress(handler: (event: TaskProgressEvent) => void) {
  return listen<TaskProgressEvent>(TAURI_EVENT.preflightProgress, (event) => handler(event.payload));
}

export function listenPreviewProgress(handler: (event: TaskProgressEvent) => void) {
  return listen<TaskProgressEvent>(TAURI_EVENT.previewProgress, (event) => handler(event.payload));
}

export function moveAuthFilesToTrash(request: TrashMoveRequest) {
  return invokeCommand<TrashMoveSummary>(TAURI_COMMAND.moveAuthFilesToTrash, { request });
}

export function convertToSub2api(request: ConvertRequest) {
  return invokeCommand<ConvertSummary>(TAURI_COMMAND.convertToSub2api, { request });
}

export function checkOutputConflicts(request: OutputConflictRequest) {
  return invokeCommand<OutputConflictSummary>(TAURI_COMMAND.checkOutputConflicts, { request });
}

export function sub2apiToCpa(request: ReverseRequest) {
  return invokeCommand<ReverseSummary>(TAURI_COMMAND.sub2apiToCpa, { request });
}

export function splitSub2api(request: SplitRequest) {
  return invokeCommand<SplitSummary>(TAURI_COMMAND.splitSub2api, { request });
}

export function previewSub2api(request: PreviewSub2apiRequest) {
  return invokeCommand<Sub2apiPreviewSummary>(TAURI_COMMAND.previewSub2api, { request });
}

export function cancelTask(taskId: string) {
  return invokeCommand<TaskSnapshot>(TAURI_COMMAND.cancelTask, { taskId });
}

export function getTaskStatus(taskId: string) {
  return invokeCommand<TaskSnapshot>(TAURI_COMMAND.getTaskStatus, { taskId });
}

export function listTasks() {
  return invokeCommand<TaskSnapshot[]>(TAURI_COMMAND.listTasks, {});
}

async function invokeCommand<T>(command: string, payload: Record<string, unknown>) {
  try {
    return await invoke<T>(command, payload);
  } catch (error) {
    throw normalizeCommandError(error);
  }
}

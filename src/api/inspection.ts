import type {
  InspectBulkMoveRequest,
  InspectBulkPreview,
  InspectBulkPreviewRequest,
  InspectResultPage,
  InspectResultPageRequest,
  InspectRequest,
  InspectSummary,
  TrashMoveSummary,
} from "../types";
import { invokeCommand } from "./bridge";
import { TAURI_COMMAND } from "./protocol";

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

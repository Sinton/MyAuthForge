import type { AuthRegistryRequest, InspectSummary, TrashMoveRequest, TrashMoveSummary } from "../types";
import { invokeCommand } from "./bridge";
import { TAURI_COMMAND } from "./protocol";

export function loadAuthDirectory(request: AuthRegistryRequest) {
  return invokeCommand<InspectSummary>(TAURI_COMMAND.loadAuthDirectory, { request });
}

export function moveAuthFilesToTrash(request: TrashMoveRequest) {
  return invokeCommand<TrashMoveSummary>(TAURI_COMMAND.moveAuthFilesToTrash, { request });
}

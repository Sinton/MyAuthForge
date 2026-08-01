import type { TaskSnapshot } from "../types";
import { invokeCommand, listenPayload } from "./bridge";
import { TAURI_COMMAND, TAURI_EVENT } from "./protocol";

export function cancelTask(taskId: string) {
  return invokeCommand<TaskSnapshot>(TAURI_COMMAND.cancelTask, { taskId });
}

export function getTaskStatus(taskId: string) {
  return invokeCommand<TaskSnapshot>(TAURI_COMMAND.getTaskStatus, { taskId });
}

export function listTasks() {
  return invokeCommand<TaskSnapshot[]>(TAURI_COMMAND.listTasks, {});
}

export function listenTaskUpdated(handler: (event: TaskSnapshot) => void) {
  return listenPayload(TAURI_EVENT.taskUpdated, handler);
}

import type { InspectTaskProgress } from "../../types";

export const AUTH_REGISTRY_BATCH_SIZE = 50;
export const INSPECT_CACHE_BATCH_SIZE = 50;

export function createInspectTaskId(prefix: string) {
  return `${prefix}-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

export function initialInspectProgress(taskId: string): InspectTaskProgress {
  return {
    kind: "inspect",
    task_id: taskId,
    phase: "starting",
    processed: 0,
    total: 0,
    counts: {},
    message: "准备开始本机巡检",
  };
}

import type { InspectTaskProgress, TaskProgressEvent } from "../../types";

export const AUTH_REGISTRY_BATCH_SIZE = 50;
export const INSPECT_CACHE_BATCH_SIZE = 50;
const PROGRESS_THROTTLE_MS = 150;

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

export function createProgressHandler(
  taskId: string,
  kind: InspectTaskProgress["kind"],
  dispatchProgress: (progress: InspectTaskProgress) => void,
) {
  let lastEmit = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let latest: TaskProgressEvent | null = null;

  const flush = () => {
    if (!latest) return;
    lastEmit = Date.now();
    dispatchProgress({ ...latest, kind });
    latest = null;
    timer = undefined;
  };

  const push = (event: TaskProgressEvent) => {
    if (event.task_id !== taskId) return;
    latest = event;
    const elapsed = Date.now() - lastEmit;
    if (elapsed >= PROGRESS_THROTTLE_MS || event.phase === "completed") {
      if (timer) clearTimeout(timer);
      flush();
      return;
    }
    if (!timer) timer = setTimeout(flush, PROGRESS_THROTTLE_MS - elapsed);
  };

  const dispose = () => {
    if (timer) clearTimeout(timer);
    timer = undefined;
    latest = null;
  };

  return { push, flush, dispose };
}

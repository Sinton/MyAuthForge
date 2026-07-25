import type { TaskKind, TaskProgressEvent, TaskSnapshot } from "../types";

const ACTIVE_STATUSES = new Set<TaskSnapshot["status"]>(["running", "cancelling"]);

export function latestActiveTask(tasks: TaskSnapshot[] | undefined, kinds: readonly TaskKind[]) {
  if (!tasks?.length) return null;
  const allowedKinds = new Set(kinds);
  return tasks.find((task) => ACTIVE_STATUSES.has(task.status) && allowedKinds.has(task.kind)) ?? null;
}

export function latestCompletedTask(tasks: TaskSnapshot[] | undefined, kinds: readonly TaskKind[]) {
  if (!tasks?.length) return null;
  const allowedKinds = new Set(kinds);
  return tasks.find((task) => task.status === "completed" && Boolean(task.outcome) && allowedKinds.has(task.kind)) ?? null;
}

export function taskSnapshotToProgress(task: TaskSnapshot): TaskProgressEvent {
  return {
    task_id: task.task_id,
    phase: task.phase,
    processed: task.processed,
    total: task.total,
    counts: task.counts,
    message: task.message,
  };
}

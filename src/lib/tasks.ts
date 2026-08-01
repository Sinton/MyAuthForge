import type { TaskKind, TaskPerformanceMetrics, TaskProgressEvent, TaskSnapshot } from "../types";

export type TaskPerformanceStat = {
  label: string;
  value: string;
  helper?: string;
};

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
    performance: task.performance,
  };
}

export function taskPerformanceStats(performance?: TaskPerformanceMetrics | null): TaskPerformanceStat[] {
  if (!performance) return [];
  const parsingMs = ["parsing", "registry", "loading"]
    .reduce((total, phase) => total + (performance.phase_durations_ms[phase] ?? 0), 0);
  return [
    { label: "任务耗时", value: formatDuration(performance.elapsed_ms) },
    ...(parsingMs > 0 ? [{ label: "解析耗时", value: formatDuration(parsingMs) }] : []),
    ...(performance.throughput_per_second > 0
      ? [{ label: "处理吞吐", value: `${formatRate(performance.throughput_per_second)} / 秒` }]
      : []),
    ...(performance.peak_active > 0
      ? [{ label: "峰值并发", value: String(performance.peak_active), helper: `峰值排队 ${performance.peak_queued}` }]
      : []),
    ...(performance.progress_events > 0
      ? [{
          label: "进度事件",
          value: String(performance.progress_events),
          helper: "已通过统一任务总线合并推送",
        }]
      : []),
    ...(performance.result_batches > 0
      ? [{ label: "缓存批次", value: String(performance.result_batches), helper: "巡检结果分批写入本地缓存" }]
      : []),
  ];
}

function formatDuration(milliseconds: number) {
  if (milliseconds < 1_000) return `${milliseconds} ms`;
  if (milliseconds < 60_000) return `${(milliseconds / 1_000).toFixed(milliseconds < 10_000 ? 1 : 0)} 秒`;
  const minutes = Math.floor(milliseconds / 60_000);
  const seconds = Math.round((milliseconds % 60_000) / 1_000);
  return `${minutes} 分 ${seconds} 秒`;
}

function formatRate(rate: number) {
  if (rate >= 100) return Math.round(rate).toLocaleString();
  return rate.toFixed(rate >= 10 ? 1 : 2);
}

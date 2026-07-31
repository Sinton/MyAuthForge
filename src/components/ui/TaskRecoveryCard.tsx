import type { TaskMetricItem } from "./TaskResultCard";
import type { TaskSnapshot } from "../../types";
import { taskPerformanceStats } from "../../lib/tasks";
import { TaskResultCard } from "./TaskResultCard";

const SUMMARY_LABELS: Record<string, string> = {
  total: "处理总数",
  accounts: "账号数量",
  written: "写入数量",
  skipped: "跳过数量",
  skipped_invalid: "无效跳过",
  duplicates_skipped: "重复跳过",
  checked_paths: "检查路径",
  conflicts: "路径冲突",
  estimated_parts: "预计分片",
  chunk_size: "每片账号",
  batches: "批次目录",
  memory_files: "页面文件",
  memory_parts: "页面分片",
};

export function TaskRecoveryCard({ task, title = "已恢复后台任务结论" }: { task: TaskSnapshot; title?: string }) {
  const outcome = task.outcome;
  if (!outcome) return null;

  return (
    <TaskResultCard
      title={title}
      description={`任务 ${task.task_id} · ${formatTime(task.updated_at)}`}
      conclusion={{
        tone: "info",
        title: "WebView 刷新后已恢复任务摘要",
        description: "为避免大数据重复进入前端，只恢复安全摘要和磁盘输出引用。",
      }}
      metrics={[
        ...outcomeMetrics(outcome.summary),
        ...taskPerformanceStats(task.performance).map((metric) => ({ ...metric, tone: "muted" as const })),
      ]}
      files={outcome.result_ref ? [{ path: outcome.result_ref }] : []}
      raw={outcome.summary}
    />
  );
}

function outcomeMetrics(summary: Record<string, unknown>): TaskMetricItem[] {
  const scalarMetrics = Object.entries(summary)
    .filter(([key]) => key !== "counts")
    .slice(0, 6)
    .flatMap(([key, value]): TaskMetricItem[] => {
      if (typeof value === "number" || typeof value === "string") {
        return [{ label: SUMMARY_LABELS[key] ?? key, value, tone: "blue" }];
      }
      if (typeof value === "boolean") {
        return [{ label: SUMMARY_LABELS[key] ?? key, value: value ? "是" : "否", tone: "blue" }];
      }
      return [];
    });

  const counts = summary.counts;
  if (!counts || typeof counts !== "object" || Array.isArray(counts)) return scalarMetrics;
  const countMetrics = Object.entries(counts as Record<string, unknown>)
    .filter(([, value]) => typeof value === "number")
    .slice(0, Math.max(0, 6 - scalarMetrics.length))
    .map(([key, value]) => ({ label: SUMMARY_LABELS[key] ?? key, value: value as number, tone: "muted" as const }));
  return [...scalarMetrics, ...countMetrics];
}

function formatTime(value: string) {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString();
}

import { recommendationFor } from "../../lib/inspectRules";
import type {
  ActionFilter,
  InspectPhase,
  InspectResult,
  InspectSummary,
  ProcessFilter,
} from "../../types";

type InspectionMetrics = ReturnType<typeof import("../../lib/inspectRules").buildInspectionMetrics>;

export function sortInspectionResults(summary: InspectSummary | null, phase: InspectPhase) {
  if (phase !== "inspected") return [];
  return summary?.results
    .slice()
    .sort((left, right) => recommendationFor(left).key.localeCompare(recommendationFor(right).key) || left.email.localeCompare(right.email)) ?? [];
}

export function filterInspectionResults(results: InspectResult[], processFilter: ProcessFilter, actionFilter: ActionFilter) {
  return results.filter((item) => {
    const action = recommendationFor(item).key;
    const needsAction = action !== "keep" && action !== "pending";
    const processOk = processFilter === "all" || (processFilter === "needs" ? needsAction : !needsAction);
    const actionOk = actionFilter === "all" || actionFilter === action;
    return processOk && actionOk;
  });
}

export function buildProcessOptions(total: number, metrics: InspectionMetrics) {
  return [
    { id: "all" as const, label: "全部", count: total },
    { id: "needs" as const, label: "需处理", count: metrics.needsAction },
    { id: "ok" as const, label: "无需处理", count: metrics.keep },
  ];
}

export function buildActionOptions(total: number, metrics: InspectionMetrics) {
  return [
    { id: "all" as const, label: "全部", count: total },
    { id: "pending" as const, label: "待巡检", count: metrics.pending },
    { id: "relogin" as const, label: "重新登录", count: metrics.relogin },
    { id: "delete" as const, label: "仅删除", count: metrics.delete },
    { id: "disable" as const, label: "仅禁用", count: metrics.disable },
    { id: "review" as const, label: "复核", count: metrics.review },
    { id: "enable" as const, label: "仅启用", count: metrics.enable },
    { id: "keep" as const, label: "保留", count: metrics.keep },
  ];
}

export function inspectionRunStateText(options: {
  loadingDirectory: boolean;
  phase: InspectPhase;
  busy: boolean;
}) {
  if (options.loadingDirectory) return "加载中";
  if (options.phase === "inspecting") return "巡检中";
  if (options.busy) return "运行中";
  if (options.phase === "inspected") return "已完成";
  if (options.phase === "loaded") return "已加载";
  return "待开始";
}

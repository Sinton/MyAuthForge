import { buildInspectionMetrics, diagnosticReason, recommendationFor } from "../../lib/inspectRules";
import type { AppendLog, InspectResult, InspectSummary } from "../../types";

export function authRegistryLogDetail(summary: InspectSummary) {
  return {
    total: summary.total,
    ready: countReadyForInspection(summary),
    disabled: summary.counts.disabled ?? countByStatus(summary, "disabled"),
    invalid: summary.counts.invalid ?? countByStatus(summary, "invalid"),
    duplicate: summary.counts.duplicate ?? countByStatus(summary, "duplicate"),
    expired: summary.counts.expired ?? countByStatus(summary, "expired"),
  };
}

export function inspectionLogDetail(summary: InspectSummary) {
  const metrics = buildInspectionMetrics(summary);
  return {
    total: summary.total,
    available: summary.counts.available ?? summary.results.filter((item) => item.group === "available").length,
    exhausted: metrics.exhausted,
    relogin: metrics.relogin,
    delete: metrics.delete,
    disable: metrics.disable,
    enable: metrics.enable,
    review: metrics.review,
    keep: metrics.keep,
  };
}

export function appendAnomalyLogs(summary: InspectSummary, appendLog: AppendLog, totalAnomalies = countAnomalies(summary)) {
  const anomalyItems = summary.results.filter((item) => anomalyLevel(item) !== null).slice(0, 50);
  for (const item of anomalyItems) {
    const level = anomalyLevel(item);
    if (!level) continue;
    const action = recommendationFor(item);
    appendLog(`账号诊断：${item.email || item.name || item.auth_index} · ${action.label}`, level, diagnosticLogDetail(item), "inspect");
  }
  if (totalAnomalies > anomalyItems.length) {
    appendLog(`账号诊断已截断：仅显示前 ${anomalyItems.length} 条异常日志。`, "warning", { total_anomalies: totalAnomalies }, "inspect");
  }
}

export function countAnomalies(summary: InspectSummary) {
  const countKeys = ["error", "expired", "invalidated", "deactivated", "exhausted", "duplicate", "invalid", "disabled"];
  const countTotal = countKeys.reduce((total, key) => total + (summary.counts[key] ?? 0), 0);
  return countTotal || summary.results.filter((item) => anomalyLevel(item) !== null).length;
}

export function isInspectAnomaly(item: InspectResult) {
  return anomalyLevel(item) !== null;
}

export function countReadyForInspection(summary: InspectSummary) {
  return summary.counts.pending ?? summary.counts.ready ?? countByStatus(summary, "ready");
}

export function errorToInspectLogDetail(error: unknown, extra: Record<string, unknown>) {
  return {
    ...extra,
    error: error instanceof Error ? { name: error.name, message: error.message } : String(error),
  };
}

function anomalyLevel(item: InspectResult) {
  const errorGroups = new Set(["error", "expired", "invalidated", "deactivated"]);
  const warningGroups = new Set(["exhausted", "duplicate", "invalid", "disabled"]);
  if (errorGroups.has(item.group)) return "error" as const;
  if (warningGroups.has(item.group) || warningGroups.has(item.status)) return "warning" as const;
  return null;
}

function diagnosticLogDetail(item: InspectResult) {
  return {
    email: item.email,
    provider: item.provider,
    status: item.status,
    group: item.group,
    status_code: item.status_code,
    error_type: item.error_type,
    error_code: item.error_code,
    diagnostic: diagnosticReason(item),
    path: item.path,
  };
}

function countByStatus(summary: InspectSummary, status: string) {
  return summary.results.filter((item) => item.status === status).length;
}

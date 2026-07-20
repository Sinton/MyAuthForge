import type { InspectResult, InspectSummary, RecommendationKey } from "../types";

export type InspectionMetrics = {
  pending: number;
  ready: number;
  disabled: number;
  relogin: number;
  delete: number;
  disable: number;
  exhausted: number;
  enable: number;
  keep: number;
  review: number;
  inspected: number;
  needsAction: number;
};

export type Recommendation = {
  key: RecommendationKey;
  label: string;
  cta: string;
};

export function buildInspectionMetrics(summary: InspectSummary | null): InspectionMetrics {
  const counts = summary?.counts ?? {};
  const pending = counts.pending ?? 0;
  const relogin = (counts.expired ?? 0) + (counts.invalidated ?? 0);
  const deleteCount = counts.deactivated ?? 0;
  const exhausted = counts.exhausted ?? 0;
  const disable = exhausted;
  const disabled = counts.disabled ?? 0;
  const enable = disabled;
  const keep = counts.available ?? 0;
  const review = (counts.error ?? 0) + (counts.invalid ?? 0) + (counts.duplicate ?? 0);
  const inspected = (summary?.total ?? 0) - pending - review - disabled;

  return {
    pending,
    ready: pending + keep + exhausted,
    disabled,
    relogin,
    delete: deleteCount,
    disable,
    exhausted,
    enable,
    keep,
    review,
    inspected: Math.max(0, inspected),
    needsAction: relogin + deleteCount + disable + enable + review,
  };
}

export function recommendationFor(
  item: Pick<InspectResult, "group"> & Partial<Pick<InspectResult, "error_code" | "diagnostic_message" | "reason">>,
): Recommendation {
  if (item.group === "pending") {
    return { key: "pending", label: "待巡检", cta: "巡检" };
  }
  if (item.group === "disabled") {
    return { key: "enable", label: "可启用", cta: "启用" };
  }
  if (item.group === "expired" || item.group === "invalidated") {
    return { key: "relogin", label: "重新登录", cta: "重新登录" };
  }
  if (item.group === "deactivated") {
    return { key: "delete", label: "删除账号", cta: "删除" };
  }
  if (item.group === "exhausted") {
    return { key: "disable", label: "禁用账号", cta: "禁用" };
  }
  if (item.group === "available") {
    return { key: "keep", label: "保留", cta: "保留" };
  }
  if (item.group === "error") {
    const text = `${item.error_code ?? ""} ${item.diagnostic_message ?? ""} ${item.reason ?? ""}`.toLowerCase();
    if (
      item.error_code === "network_error" ||
      text.includes("网络请求失败") ||
      text.includes("proxy") ||
      text.includes("connect")
    ) {
      return { key: "review", label: "检查代理", cta: "检查" };
    }
    return { key: "review", label: "查看原始响应", cta: "复核" };
  }
  return { key: "review", label: "人工复核", cta: "复核" };
}

export function diagnosticReason(item: Pick<InspectResult, "diagnostic_message" | "reason" | "status_message">) {
  return item.reason || item.diagnostic_message || item.status_message;
}

export function codexPlanLabel(value?: string | null) {
  const planType = value?.trim();
  if (!planType) return null;
  const normalized = planType.toLowerCase();
  if (normalized === "codex" || normalized === "openai" || normalized === "oauth" || normalized === "unknown" || normalized === "bearer") {
    return null;
  }
  if (normalized === "k12") return "K12";
  if (normalized === "team") return "Team";
  if (normalized === "plus") return "Plus";
  if (normalized === "free") return "Free";
  if (normalized === "pro") return "Pro";
  if (normalized === "prolite" || normalized === "pro-lite" || normalized === "pro_lite") return "Pro Lite";
  return planType;
}

export function statusText(key: string) {
  const map: Record<string, string> = {
    pending: "待巡检",
    disabled: "已禁用",
    available: "文件已启用",
    exhausted: "额度耗尽",
    expired: "登录已过期",
    invalidated: "访问令牌失效",
    deactivated: "工区停用",
    invalid: "认证文件无效",
    duplicate: "重复账号",
    error: "探测失败",
  };
  return map[key] ?? key;
}

export function authStatusText(key: string) {
  const map: Record<string, string> = {
    ready: "文件已启用",
    disabled: "已禁用",
    invalid: "无效/复核",
    expired: "已过期",
    duplicate: "重复账号",
  };
  return map[key] ?? key;
}

export function refreshStatusText(key: string) {
  const map: Record<string, string> = {
    success: "本次临时刷新成功",
    failed: "刷新失败，需重新登录",
  };
  return map[key] ?? key;
}

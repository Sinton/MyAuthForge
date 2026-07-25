import clsx from "clsx";
import { Ban, RefreshCw, Trash2 } from "lucide-react";
import { authStatusText, codexPlanLabel, diagnosticReason, recommendationFor, refreshStatusText } from "../../lib/inspectRules";
import { fileName } from "../../lib/path";
import type { AppendLog, InspectResult } from "../../types";

type InspectTableProps = {
  items: InspectResult[];
  movingToTrash: boolean;
  readOnly?: boolean;
  appendLog: AppendLog;
  moveItemsToTrash: (items: InspectResult[], label: string) => Promise<void>;
};

export function InspectTable({ items, movingToTrash, readOnly = false, appendLog, moveItemsToTrash }: InspectTableProps) {
  return (
    <div className="inspection-table">
      <div className="inspection-list-head" aria-hidden="true">
        <span>账号</span>
        <span>认证文件状态</span>
        <span>HTTP 状态</span>
        <span>额度使用率</span>
        <span>建议动作</span>
        <span>操作</span>
      </div>
      <div className="inspection-list" role="list">
        {items.slice(0, 500).map((item) => {
          const action = recommendationFor(item);
          const primaryUsedPercent = normalizePercent(item.primary_used_percent ?? item.used_percent);
          const secondaryUsedPercent = normalizePercent(item.secondary_used_percent);
          const statusReason = authFileStatusReason(item);
          const accountReason = accountReasonText(item);
          return (
            <article className={clsx("inspect-row-card", item.group, action.key)} key={`${item.auth_index}-${item.path}`} role="listitem">
              <div className="inspect-row-main">
                <div className="account-cell inspect-row-account">
                  <strong>{item.email}</strong>
                  <code>
                    {fileName(item.path)} · {item.auth_index}
                  </code>
                  <div className="account-tags">
                    <span>{accountTagLabel(item)}</span>
                    {item.refresh_status && (
                      <span className={clsx("refresh-tag", item.refresh_status)}>
                        {item.refresh_message || refreshStatusText(item.refresh_status)}
                      </span>
                    )}
                  </div>
                  <small className={clsx("account-reason", accountReason.tone === "critical" && "critical")}>{accountReason.text}</small>
                  {item.error_type || item.error_code ? (
                    <div className="diagnostic-tags">
                      {item.error_type && <span>错误类型：{item.error_type}</span>}
                      {item.error_code && <span>错误码：{item.error_code}</span>}
                    </div>
                  ) : null}
                </div>

                <div className="status-cell inspect-row-status">
                  <span className={clsx("pill", item.status)} title={item.status}>
                    {authStatusText(item.status)}
                  </span>
                  <small>{statusReason}</small>
                </div>

                <div className="inspect-row-http">
                  <span className={clsx("http-status", httpTone(item))}>{httpStatusText(item)}</span>
                </div>

                <div className="quota-stack compact">
                  <QuotaLine label="5 小时限额" usedPercent={primaryUsedPercent} resetAt={item.primary_reset_at} />
                  <QuotaLine label="周限额" usedPercent={secondaryUsedPercent} resetAt={item.secondary_reset_at} />
                </div>

                <div className="inspect-row-suggestion">
                  <span className={clsx("action-pill", action.key)}>{action.label}</span>
                </div>

                <div className="inspect-row-operation">
                  {readOnly ? (
                    <span className="noop-action">仅查看</span>
                  ) : action.key === "keep" ? (
                    <span className="noop-action">无需执行</span>
                  ) : (
                    <div className="row-actions">
                      <button
                        onClick={() =>
                          action.key === "delete"
                            ? moveItemsToTrash([item], `${item.email}：${action.label}`)
                            : appendLog(`${item.email}：${action.label}`, "info", { email: item.email, action: action.key, path: item.path }, "inspect")
                        }
                        disabled={movingToTrash}
                      >
                        {action.key === "delete" ? <Trash2 size={15} /> : action.key === "disable" ? <Ban size={15} /> : <RefreshCw size={15} />}
                        {action.cta}
                      </button>
                      {action.key !== "delete" && (
                        <button className="delete-mini" onClick={() => moveItemsToTrash([item], `${item.email}：删除`)} disabled={movingToTrash}>
                          <Trash2 size={15} />
                          删除
                        </button>
                      )}
                    </div>
                  )}
                </div>
              </div>

              {item.raw_response && (
                <details className="raw-response-panel">
                  <summary>查看原始响应</summary>
                  <pre>{item.raw_response}</pre>
                </details>
              )}
            </article>
          );
        })}
      </div>
    </div>
  );
}

function QuotaLine({
  label,
  usedPercent,
  resetAt,
}: {
  label: string;
  usedPercent: number | null;
  resetAt?: string | null;
}) {
  const remainingPercent = usedPercent == null ? null : Math.max(0, Math.min(100, 100 - usedPercent));
  return (
    <div className="quota-line">
      <div className="quota-line-head">
        <span>{label}</span>
        <strong>{usedPercent == null ? "未知" : `已用 ${usedPercent.toFixed(1)}%`}</strong>
      </div>
      <span className="quota-track" title={remainingPercent == null ? "剩余额度未知" : `剩余 ${remainingPercent.toFixed(1)}%`}>
        <span className={quotaFillTone(remainingPercent)} style={{ width: `${Math.round(remainingPercent ?? 0)}%` }} />
      </span>
      <small>{resetAt ? `重置 ${formatResetTime(resetAt)}` : "暂无重置时间"}</small>
    </div>
  );
}

function normalizePercent(value?: number | null) {
  return value == null ? null : Math.max(0, Math.min(100, value));
}

function quotaFillTone(remainingPercent: number | null) {
  if (remainingPercent == null) return "medium";
  if (remainingPercent >= 70) return "high";
  if (remainingPercent >= 30) return "medium";
  return "low";
}

function accountTagLabel(item: InspectResult) {
  const packageName = codexPlanLabel(item.plan_type || item.account_type);
  if (packageName) return `套餐: ${packageName}`;
  return item.provider;
}

function httpStatusText(item: InspectResult) {
  if (item.status_code) return String(item.status_code);
  if (item.group === "pending") return "待巡检";
  if (item.group === "disabled" || item.group === "duplicate" || item.group === "invalid" || item.group === "expired") return "已跳过";
  if (item.group === "error") return "请求失败";
  return "-";
}

function httpTone(item: InspectResult) {
  if (item.status_code && item.status_code >= 200 && item.status_code < 300) return "ok";
  if (item.status_code || item.group === "error") return "error";
  return "muted";
}

function authFileStatusReason(item: InspectResult) {
  const message = item.status_message?.trim();
  if (message) return message;
  if (item.status === "ready") return "认证文件已加载";
  if (item.status === "disabled") return "认证文件已禁用";
  if (item.status === "expired") return "认证元数据已过期";
  if (item.status === "duplicate") return "重复 auth_index，已跳过";
  if (item.status === "invalid") return "认证文件需要复核";
  return authStatusText(item.status);
}

function friendlyReason(item: InspectResult) {
  const reason = diagnosticReason(item);
  if (reason.includes("error sending request") || reason.includes("dispatch failure") || reason.includes("error trying to connect")) {
    return "网络请求失败，请检查代理或本机连接";
  }
  if (item.group === "available") return reason && reason !== "可用" ? reason : "周额度仍可用，无需处理";
  if (item.group === "exhausted") return "额度达到阈值，但账号仍保留在列表中";
  return reason || item.account_id || "等待巡检";
}

function accountReasonText(item: InspectResult): { text: string; tone: "default" | "critical" } {
  if (item.group === "invalidated" || item.group === "expired") {
    return { text: "认证已失效，需要重新登录", tone: "critical" };
  }
  return { text: friendlyReason(item), tone: "default" };
}

function formatResetTime(value: string) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return date.toLocaleString(undefined, {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

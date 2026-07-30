import { describe, expect, it } from "vitest";
import { authStatusText, buildInspectionMetrics, codexPlanLabel, diagnosticReason, recommendationFor, refreshStatusText, statusText } from "./inspectRules";
import type { InspectResult, InspectSummary } from "../types";

function inspectResult(group: string): InspectResult {
  return {
    auth_index: "local-test",
    name: "person@example.com",
    provider: "codex",
    email: "person@example.com",
    account_id: "acct-test",
    source: "file",
    path: "auth.json",
    size: 1,
    modtime: "",
    status: "ready",
    status_message: "",
    disabled: false,
    unavailable: false,
    account_type: null,
    plan_type: null,
    account: null,
    last_refresh: null,
    expires_at: null,
    group,
    used_percent: null,
    primary_used_percent: null,
    primary_reset_at: null,
    secondary_used_percent: null,
    secondary_reset_at: null,
    reason: "",
    status_code: null,
    refresh_status: null,
    refresh_message: null,
    error_type: null,
    error_code: null,
    diagnostic_message: null,
    raw_response: null,
  };
}

describe("inspectRules", () => {
  it("builds dashboard metrics from backend counts", () => {
    const summary: InspectSummary = {
      total: 12,
      results: [],
      counts: {
        pending: 2,
        available: 3,
        exhausted: 1,
        disabled: 2,
        expired: 1,
        invalidated: 1,
        deactivated: 1,
        invalid: 1,
      },
    };

    expect(buildInspectionMetrics(summary)).toEqual({
      pending: 2,
      ready: 6,
      disabled: 2,
      relogin: 2,
      delete: 1,
      disable: 1,
      exhausted: 1,
      enable: 2,
      keep: 3,
      review: 1,
      inspected: 7,
      needsAction: 7,
    });
  });

  it("maps groups to stable recommendation actions", () => {
    expect(recommendationFor(inspectResult("pending"))).toMatchObject({ key: "pending", cta: "巡检" });
    expect(recommendationFor(inspectResult("disabled"))).toMatchObject({ key: "enable", cta: "启用" });
    expect(recommendationFor(inspectResult("expired"))).toMatchObject({ key: "relogin", cta: "重新登录" });
    expect(recommendationFor(inspectResult("invalidated"))).toMatchObject({ key: "relogin", cta: "重新登录" });
    expect(recommendationFor(inspectResult("deactivated"))).toMatchObject({ key: "delete", cta: "删除" });
    expect(recommendationFor(inspectResult("exhausted"))).toMatchObject({ key: "disable", cta: "禁用" });
    expect(recommendationFor(inspectResult("available"))).toMatchObject({ key: "keep", cta: "保留" });
    expect(recommendationFor({ ...inspectResult("error"), error_code: "network_error" })).toMatchObject({ key: "review", label: "检查代理" });
    expect(recommendationFor({ ...inspectResult("error"), error_code: "http_503" })).toMatchObject({ key: "review", label: "查看原始响应" });
    expect(recommendationFor(inspectResult("weird"))).toMatchObject({ key: "review", cta: "复核" });
  });

  it("prioritizes classified action reasons over upstream diagnostic messages", () => {
    expect(
      diagnosticReason({
        diagnostic_message: "Your authentication token has been invalidated. Please try signing in again.",
        reason: "接口返回 401，认证令牌已失效，建议重新登录账号",
        status_message: "文件可巡检",
      }),
    ).toBe("接口返回 401，认证令牌已失效，建议重新登录账号");
    expect(diagnosticReason({ diagnostic_message: null, reason: "认证失败", status_message: "文件可巡检" })).toBe("认证失败");
    expect(diagnosticReason({ diagnostic_message: null, reason: "", status_message: "文件可巡检" })).toBe("文件可巡检");
  });

  it("keeps status labels centralized", () => {
    expect(statusText("expired")).toBe("登录已过期");
    expect(statusText("invalidated")).toBe("访问令牌失效");
    expect(statusText("unknown_status")).toBe("unknown_status");
    expect(authStatusText("ready")).toBe("文件已启用");
    expect(authStatusText("disabled")).toBe("已禁用");
    expect(authStatusText("invalid")).toBe("无效/复核");
    expect(authStatusText("expired")).toBe("已过期");
    expect(authStatusText("duplicate")).toBe("重复账号");
    expect(authStatusText("custom")).toBe("custom");
    expect(refreshStatusText("success")).toBe("本次临时刷新成功");
    expect(refreshStatusText("failed")).toBe("刷新失败，需重新登录");
    expect(refreshStatusText("custom")).toBe("custom");
  });

  it("maps Codex plan labels without treating provider as package", () => {
    expect(codexPlanLabel("k12")).toBe("K12");
    expect(codexPlanLabel("team")).toBe("Team");
    expect(codexPlanLabel("pro_lite")).toBe("Pro Lite");
    expect(codexPlanLabel("enterprise")).toBe("enterprise");
    expect(codexPlanLabel("codex")).toBeNull();
    expect(codexPlanLabel(null)).toBeNull();
  });
});

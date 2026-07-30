import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { InspectTable } from "./InspectTable";
import type { InspectResult } from "../../types";

function inspectResult(overrides: Partial<InspectResult> = {}): InspectResult {
  return {
    auth_index: "local-test",
    name: "person@example.com",
    provider: "codex",
    email: "person@example.com",
    account_id: "acct-test",
    source: "file",
    path: "C:\\auth\\person.json",
    size: 1,
    modtime: "",
    status: "ready",
    status_message: "文件可巡检",
    disabled: false,
    unavailable: false,
    account_type: null,
    plan_type: null,
    account: null,
    last_refresh: null,
    expires_at: null,
    group: "invalidated",
    used_percent: null,
    primary_used_percent: null,
    primary_reset_at: null,
    secondary_used_percent: null,
    secondary_reset_at: null,
    reason: "认证失败",
    status_code: 401,
    refresh_status: null,
    refresh_message: null,
    error_type: "authentication_error",
    error_code: "token_invalidated",
    diagnostic_message: "接口返回 401，认证令牌已失效，建议重新登录账号",
    raw_response: '{\n  "error": "token_invalidated"\n}',
    ...overrides,
  } as InspectResult;
}

describe("InspectTable", () => {
  it("renders diagnostic evidence and raw upstream response", () => {
    const html = renderToStaticMarkup(
      <InspectTable
        items={[
          inspectResult({
            reason: "接口返回 401，认证令牌已失效，建议重新登录账号",
            diagnostic_message: "Your authentication token has been invalidated. Please try signing in again.",
            raw_response: '{\n  "message": "Your authentication token has been invalidated. Please try signing in again."\n}',
          }),
        ]}
        movingToTrash={false}
        appendLog={vi.fn()}
        moveItemsToTrash={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(html).toContain("inspection-list");
    expect(html).toContain("inspect-row-card");
    expect(html).toContain("错误类型");
    expect(html).toContain("authentication_error");
    expect(html).toContain("错误码");
    expect(html).toContain("token_invalidated");
    expect(html).toContain("account-reason critical");
    expect(html).toContain("认证已失效，需要重新登录");
    expect(html).toContain("<small>文件可巡检</small>");
    expect(html).not.toContain("<small>接口返回 401，认证令牌已失效，建议重新登录账号");
    expect(html).toContain("查看原始响应");
  });

  it("keeps auth file status reason separate from refresh diagnostics", () => {
    const html = renderToStaticMarkup(
      <InspectTable
        items={[
          inspectResult({
            status: "ready",
            status_message: "认证文件已加载",
            reason: '刷新失败，需重新登录：token refresh HTTP 401: {"error":"invalid_request_error"}',
            refresh_status: "failed",
            refresh_message: "刷新失败，需重新登录",
          }),
        ]}
        movingToTrash={false}
        appendLog={vi.fn()}
        moveItemsToTrash={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(html).toContain("文件已启用");
    expect(html).toContain("认证文件已加载");
    expect(html).toContain("刷新失败，需重新登录");
    expect(html).toContain('<small>认证文件已加载</small>');
    expect(html).not.toContain('<small>刷新失败，需重新登录：token refresh HTTP 401');
  });

  it("does not render raw response panel when upstream body is absent", () => {
    const html = renderToStaticMarkup(
      <InspectTable
        items={[inspectResult({ raw_response: null, error_code: null, error_type: null })]}
        movingToTrash={false}
        appendLog={vi.fn()}
        moveItemsToTrash={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(html).not.toContain("查看原始响应");
    expect(html).not.toContain("错误码");
  });

  it("renders a real Codex plan package label", () => {
    const html = renderToStaticMarkup(
      <InspectTable
        items={[
          inspectResult({
            plan_type: "k12",
            account_type: "k12",
            provider: "codex",
            group: "available",
            reason: "可用",
            status_code: 200,
            diagnostic_message: null,
            error_code: null,
            error_type: null,
            raw_response: null,
          }),
        ]}
        movingToTrash={false}
        appendLog={vi.fn()}
        moveItemsToTrash={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(html).toContain("套餐: K12");
    expect(html).toContain("周额度仍可用，无需处理");
    expect(html.match(/套餐: K12/g)).toHaveLength(1);
    expect(html).not.toContain("套餐: codex");
  });

  it("does not treat provider-only account_type as package", () => {
    const html = renderToStaticMarkup(
      <InspectTable
        items={[
          inspectResult({
            account_type: "codex",
            provider: "codex",
            group: "available",
            reason: "可用",
            status_code: 200,
            diagnostic_message: null,
            error_code: null,
            error_type: null,
            raw_response: null,
          }),
        ]}
        movingToTrash={false}
        appendLog={vi.fn()}
        moveItemsToTrash={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(html).toContain(">codex</span>");
    expect(html).not.toContain("套餐: codex");
  });

  it("keeps short-window threshold accounts when weekly quota is available", () => {
    const html = renderToStaticMarkup(
      <InspectTable
        items={[
          inspectResult({
            group: "available",
            reason: "5 小时额度达到阈值，但周额度仍可用，暂不禁用账号",
            status_code: 200,
            primary_used_percent: 100,
            secondary_used_percent: 17,
            diagnostic_message: null,
            error_code: null,
            error_type: null,
            raw_response: null,
          }),
        ]}
        movingToTrash={false}
        appendLog={vi.fn()}
        moveItemsToTrash={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(html).toContain("5 小时额度达到阈值，但周额度仍可用，暂不禁用账号");
    expect(html).toContain("保留");
    expect(html).toContain("无需执行");
    expect(html).not.toContain("action-pill disable");
  });

  it("fills quota bars by remaining percent while keeping used percent text", () => {
    const html = renderToStaticMarkup(
      <InspectTable
        items={[
          inspectResult({
            group: "available",
            reason: "可用",
            status_code: 200,
            primary_used_percent: 28,
            secondary_used_percent: 96,
          }),
        ]}
        movingToTrash={false}
        appendLog={vi.fn()}
        moveItemsToTrash={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(html).toContain("已用 28.0%");
    expect(html).toContain("width:72%");
    expect(html).toContain("high");
    expect(html).toContain("已用 96.0%");
    expect(html).toContain("width:4%");
    expect(html).toContain("low");
  });
});

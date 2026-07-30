import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { buildInspectionMetrics } from "../../lib/inspectRules";
import type { InspectResult, InspectSummary } from "../../types";
import { InspectResults } from "./InspectResults";
import type { InspectController } from "./useInspectController";

const result: InspectResult = {
  auth_index: "local-loaded",
  name: "loaded@example.com",
  provider: "codex",
  email: "loaded@example.com",
  account_id: "acct-loaded",
  source: "file",
  path: "C:\\auth\\loaded.json",
  size: 10,
  modtime: "2026-07-09T00:00:00Z",
  status: "ready",
  status_message: "认证文件可巡检",
  disabled: false,
  unavailable: false,
  account_type: null,
  plan_type: "k12",
  account: null,
  last_refresh: null,
  expires_at: null,
  group: "pending",
  used_percent: null,
  primary_used_percent: null,
  primary_reset_at: null,
  secondary_used_percent: null,
  secondary_reset_at: null,
  reason: "认证文件已加载，等待巡检",
  status_code: null,
  refresh_status: null,
  refresh_message: null,
  error_type: null,
  error_code: null,
  diagnostic_message: null,
  raw_response: null,
};

function controllerMock(phase: "loaded" | "inspecting" | "inspected"): InspectController {
  const inspectedResult = phase === "inspected" ? { ...result, group: "available", reason: "周额度仍可用，无需处理", status_code: 200 } : result;
  const summary: InspectSummary = {
    total: 1,
    results: [inspectedResult],
    counts: phase === "inspected" ? { available: 1 } : { pending: 1 },
  };
  const metrics = buildInspectionMetrics(summary);

  return {
    state: {
      inputPath: "C:\\auth",
      recursive: true,
      proxy: "",
      concurrency: 8,
      threshold: 100,
      configOpen: false,
      processFilter: "all",
      actionFilter: "all",
      page: 1,
      pageSize: 50,
      summary,
      phase,
      progress:
        phase === "inspecting"
          ? {
              kind: "inspect",
              task_id: "inspect-test",
              phase: "inspecting",
              processed: 7,
              total: 20,
              counts: { available: 3, error: 1 },
              message: "已巡检 7/20 个账号",
            }
          : null,
      loadingDirectory: false,
      movingToTrash: false,
      lastRun: "12:00:00",
      resultCacheTaskId: "",
      resultFilteredTotal: 1,
      resultTotalPages: 1,
      recoveringResults: false,
      resultRecoveryError: "",
      resultReadOnly: false,
      resultRecoveryRevision: 0,
    },
    metrics,
    sorted: phase === "inspected" ? [inspectedResult] : [],
    filtered: phase === "inspected" ? [inspectedResult] : [],
    paged: phase === "inspected" ? [inspectedResult] : [],
    filteredTotal: phase === "inspected" ? 1 : 0,
    currentPage: 1,
    totalPages: 1,
    serverPaged: false,
    processOptions: [
      { id: "all", label: "全部", count: 1 },
      { id: "needs", label: "需处理", count: metrics.needsAction },
      { id: "ok", label: "无需处理", count: metrics.keep },
    ],
    actionOptions: [
      { id: "all", label: "全部", count: 1 },
      { id: "pending", label: "待巡检", count: metrics.pending },
      { id: "keep", label: "保留", count: metrics.keep },
    ],
    inspectAccounts: vi.fn(),
    moveItemsToTrash: vi.fn(),
    setProcessFilter: vi.fn(),
    setActionFilter: vi.fn(),
    setPage: vi.fn(),
    setPageSize: vi.fn(),
  } as unknown as InspectController;
}

describe("InspectResults", () => {
  it("keeps loaded auth registry out of the result list", () => {
    const html = renderToStaticMarkup(<InspectResults controller={controllerMock("loaded")} appendLog={vi.fn()} />);

    expect(html).toContain("认证来源已加载");
    expect(html).toContain("本地 Auth Registry 已加载");
    expect(html).toContain("开始本机巡检");
    expect(html).not.toContain("loaded@example.com");
    expect(html).not.toContain("inspection-list");
  });

  it("renders account cards after inspection finishes", () => {
    const html = renderToStaticMarkup(<InspectResults controller={controllerMock("inspected")} appendLog={vi.fn()} />);

    expect(html).toContain("巡检结果");
    expect(html).toContain("loaded@example.com");
    expect(html).toContain("inspection-list");
    expect(html).toContain("显示 1-1 / 1");
    expect(html).toContain("1 / 1");
  });

  it("renders streaming progress while inspection is running", () => {
    const html = renderToStaticMarkup(<InspectResults controller={controllerMock("inspecting")} appendLog={vi.fn()} />);

    expect(html).toContain("巡检进行中");
    expect(html).toContain("已巡检 7/20 个账号");
    expect(html).toContain("7/20");
    expect(html).not.toContain("loaded@example.com");
    expect(html).not.toContain("inspection-list");
  });
});

import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { InspectMetricsGrid } from "./InspectMetricsGrid";
import type { InspectController } from "./useInspectController";

function controllerMock(): InspectController {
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
      summary: {
        total: 12,
        results: [],
        counts: {},
      },
      phase: "inspected",
      loadingDirectory: false,
      movingToTrash: false,
      lastRun: "12:00:00",
    },
    metrics: {
      pending: 0,
      ready: 12,
      disabled: 0,
      relogin: 3,
      delete: 1,
      disable: 2,
      exhausted: 2,
      enable: 0,
      keep: 6,
      review: 0,
      inspected: 12,
      needsAction: 6,
    },
  } as unknown as InspectController;
}

describe("InspectMetricsGrid", () => {
  it("renders CPAMP style action-oriented overview cards", () => {
    const html = renderToStaticMarkup(<InspectMetricsGrid controller={controllerMock()} />);

    expect(html).toContain("巡检集合");
    expect(html).toContain("认证文件 12 个");
    expect(html).toContain("本次探测");
    expect(html).toContain("共 12 个 · 已完成");
    expect(html).toContain("建议删除");
    expect(html).toContain("建议禁用");
    expect(html).toContain("建议启用");
    expect(html).toContain("需重新登录");
  });
});

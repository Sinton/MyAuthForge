import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { InspectProgressPanel } from "./InspectProgressPanel";

describe("InspectProgressPanel", () => {
  it("renders CPAMP-style inspection progress in the run band", () => {
    const html = renderToStaticMarkup(
      <InspectProgressPanel
        concurrency={8}
        progress={{
          kind: "inspect",
          task_id: "inspect-test",
          phase: "inspecting",
          processed: 7,
          total: 20,
          counts: { available: 3, error: 1 },
          message: "已巡检 7/20 个账号",
        }}
      />,
    );

    expect(html).toContain("巡检进度");
    expect(html).toContain("35%");
    expect(html).toContain("已完成 7 / 20");
    expect(html).toContain("进行中 8");
    expect(html).toContain("待处理 13");
    expect(html).toContain("run-progress-card");
  });

  it("renders an immediate zero-percent starting state", () => {
    const html = renderToStaticMarkup(
      <InspectProgressPanel
        progress={{
          kind: "inspect",
          task_id: "inspect-start",
          phase: "starting",
          processed: 0,
          total: 0,
          counts: {},
          message: "准备开始本机巡检",
        }}
      />,
    );

    expect(html).toContain("巡检进度");
    expect(html).toContain("0%");
    expect(html).toContain("准备中");
    expect(html).toContain("准备开始本机巡检");
    expect(html).not.toContain("待处理 0");
  });
});

import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { ScenarioCard } from "./ScenarioCard";
import { WorkflowActionBar } from "./WorkflowActionBar";

describe("workflow UI components", () => {
  it("renders scenario cards with selected and recommendation states", () => {
    const html = renderToStaticMarkup(
      <ScenarioCard title="CPA/Token 合并为 Sub2API" description="批量汇总认证 JSON" selected badge="推荐" meta="适合批量导入" onClick={vi.fn()} />,
    );

    expect(html).toContain("scenario-card selected");
    expect(html).toContain("CPA/Token 合并为 Sub2API");
    expect(html).toContain("推荐");
    expect(html).toContain("适合批量导入");
  });

  it("renders workflow action bar with disabled actions", () => {
    const html = renderToStaticMarkup(
      <WorkflowActionBar
        title="下一步动作"
        description="串联后续页面"
        actions={[
          { key: "convert", label: "用于账号互转", tone: "primary", onSelect: vi.fn() },
          { key: "split", label: "继续分片", disabled: true, description: "需要 Sub2API 文件", onSelect: vi.fn() },
        ]}
      />,
    );

    expect(html).toContain("workflow-action-bar");
    expect(html).toContain("用于账号互转");
    expect(html).toContain("继续分片");
    expect(html).toContain("disabled");
  });
});

import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { deriveSplitOutputPrefix, SplitPanel } from "./SplitPanel";

describe("SplitPanel", () => {
  it("renders preview-first split workflow", () => {
    const html = renderToStaticMarkup(<SplitPanel busy={false} runTask={vi.fn()} onSharedSourceChange={vi.fn()} onNavigate={vi.fn()} />);

    expect(html).toContain("超大 Sub2API JSON 分片");
    expect(html).toContain("选择 Sub2API 来源");
    expect(html).toContain("分片设置与预览");
    expect(html).toContain("生成预览");
    expect(html).toContain("高级输入");
    expect(html).toContain("推荐值 300");
    expect(html).toContain("split-tool-panel");
    expect(html).toContain("split-task-sheet");
    expect(html).not.toContain("page-intro");
    expect(html).not.toContain("task-step-card");
    expect(html).not.toContain("preview-card");
    expect(html).toContain("请选择或粘贴 Sub2API JSON 文件路径");
    expect(html).toContain("选择文件后自动生成");
    expect(html).not.toContain("sub2api-account-cpa-all.json");
    expect(html).toContain('value="300"');
  });

  it("derives the output prefix from a selected JSON path", () => {
    expect(deriveSplitOutputPrefix("E:\\exports\\accounts.json")).toBe("E:\\exports\\accounts");
    expect(deriveSplitOutputPrefix("/tmp/accounts.JSON")).toBe("/tmp/accounts");
    expect(deriveSplitOutputPrefix("  ")).toBe("");
  });
});

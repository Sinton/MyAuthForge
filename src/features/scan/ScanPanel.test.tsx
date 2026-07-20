import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { ScanPanel } from "./ScanPanel";

describe("ScanPanel", () => {
  it("positions directory scan as a preflight page", () => {
    const html = renderToStaticMarkup(<ScanPanel busy={false} runTask={vi.fn()} onSharedSourceChange={vi.fn()} onNavigate={vi.fn()} />);

    expect(html).toContain("目录预检");
    expect(html).toContain("选择待预检目录");
    expect(html).toContain("预检用途");
    expect(html).toContain("开始预检");
    expect(html).toContain("只做本地文件统计");
    expect(html).not.toContain(">扫描<");
  });
});

import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { LogPanel } from "./LogPanel";
import type { AppLogEntry } from "../../types";

function logEntry(overrides: Partial<AppLogEntry> = {}): AppLogEntry {
  return {
    id: "log-1",
    level: "error",
    scope: "inspect",
    message: "账号诊断：person@example.com",
    detail: {
      email: "person@example.com",
      error_code: "token_invalidated",
    },
    createdAtMs: Date.UTC(2026, 0, 2, 3, 4, 5),
    ...overrides,
  };
}

describe("LogPanel", () => {
  it("renders CPAMP style filters, levels and collapsed detail toggles", () => {
    const html = renderToStaticMarkup(
      <LogPanel
        scopeLabel="Codex 账号巡检"
        initialCollapsed={false}
        log={[
          logEntry(),
          logEntry({ id: "log-2", level: "success", message: "巡检结果汇总", detail: { total: 2 } }),
        ]}
      />,
    );

    expect(html).toContain("运行日志");
    expect(html).toContain("Codex 账号巡检");
    expect(html).toContain("全部");
    expect(html).toContain("成功");
    expect(html).toContain("错误");
    expect(html).toContain("log-error");
    expect(html).toContain("log-detail-panel");
    expect(html).toContain("查看详情");
    expect(html).toContain("json-viewer");
    expect(html).toContain("结构化");
    expect(html).toContain("原始");
    expect(html).toContain("json-key");
    expect(html).toContain("person@example.com");
    expect(html).not.toContain("log-detail raw");
    expect(html).toContain("<summary");
    expect(html).not.toContain("log-detail-panel\" open");
    expect(html).toContain("复制全部");
    expect(html).toContain("log-drawer expanded");
    expect(html).toContain("aria-label=\"收起运行日志\"");
    expect(html).toContain("lucide-chevron-down");
  });

  it("falls back to raw detail for non JSON strings", () => {
    const html = renderToStaticMarkup(
      <LogPanel
        scopeLabel="Codex 账号巡检"
        initialCollapsed={false}
        log={[logEntry({ detail: "plain upstream error" })]}
      />,
    );

    expect(html).toContain("log-detail raw");
    expect(html).toContain("plain upstream error");
    expect(html).not.toContain("json-viewer");
  });

  it("renders collapsed state by default for populated logs", () => {
    const html = renderToStaticMarkup(<LogPanel scopeLabel="Codex 账号巡检" log={[logEntry()]} />);

    expect(html).toContain("log-drawer collapsed");
    expect(html).toContain("log-collapsed-preview");
    expect(html).toContain("账号诊断：person@example.com");
    expect(html).toContain("aria-label=\"展开运行日志\"");
    expect(html).toContain("lucide-chevron-up");
    expect(html).not.toContain("运行日志级别筛选");
    expect(html).not.toContain("token_invalidated");
  });

  it("renders an empty state when there are no logs", () => {
    const html = renderToStaticMarkup(<LogPanel scopeLabel="Codex 账号巡检" initialCollapsed={false} log={[]} />);

    expect(html).toContain("暂无运行日志");
    expect(html).toContain("disabled");
  });
});

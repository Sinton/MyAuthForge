import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { App } from "./App";

describe("App shell", () => {
  it("uses a desktop client shell and keeps real actions", () => {
    const html = renderToStaticMarkup(<App />);

    expect(html).not.toContain("目录预检");
    expect(html).toContain("client-shell");
    expect(html).toContain("client-nav");
    expect(html).toContain("client-workspace");
    expect(html).not.toContain("client-statusbar");
    expect(html).not.toContain("本地工具模式");
    expect(html).not.toContain("Sub2API Forge 就绪。");
    expect(html).toContain("推荐流程");
    expect(html).toContain("Codex 账号巡检");
    expect(html).toContain("CPA / Token 与 Sub2API 格式互转");
    expect(html).toContain("把超大 Sub2API 文件拆成小片");
    expect(html).toContain("巡检");
    expect(html).toContain("互转");
    expect(html).toContain("分片");
    expect(html).toContain("刷新");
    expect(html).toContain("参考");
    expect(html).toContain("重新加载");
    expect(html).toContain("GitHub");
    expect(html).not.toContain("client-rail");
    expect(html).not.toContain("rail-tab");
    expect(html).not.toContain("tool-commandbar");
    expect(html).not.toContain("top-tabs");
    expect(html).not.toContain("展开导航");
    expect(html).not.toContain("语言");
    expect(html).not.toContain("视觉效果");
    expect(html).not.toContain("退出");
  });
});

import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { TaskResultCard } from "./TaskResultCard";

describe("TaskResultCard", () => {
  it("renders metrics, issues, file list and collapsed raw result", () => {
    const html = renderToStaticMarkup(
      <TaskResultCard
        title="转换结果"
        description="结构化摘要"
        conclusion={{ tone: "warning", title: "已生成 2 个输出项", description: "部分账号已跳过" }}
        metrics={[
          { label: "账号数", value: 3, tone: "green" },
          { label: "跳过", value: 1, tone: "amber" },
        ]}
        issues={[{ message: "demo.json: 缺少 email", tone: "warning" }]}
        files={[{ path: "E:\\out\\part01.json" }, { name: "inline.json", content: "{}" }]}
        raw={{ accounts: 3 }}
      />,
    );

    expect(html).toContain("转换结果");
    expect(html).toContain("已生成 2 个输出项");
    expect(html).toContain("部分账号已跳过");
    expect(html).toContain("task-conclusion warning");
    expect(html).toContain("结构化摘要");
    expect(html).toContain("账号数");
    expect(html).toContain("demo.json: 缺少 email");
    expect(html).toContain("文件清单");
    expect(html).toContain("part01.json");
    expect(html).toContain("查看原始结果 / 调试信息");
    expect(html).toContain("raw-result");
    expect(html).not.toContain("<details class=\"result raw-result\" open");
    expect(html).not.toContain("&quot;accounts&quot;");
  });
});

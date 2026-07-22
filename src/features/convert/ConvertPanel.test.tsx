import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { ConvertPanel, ReverseBatchSettings, ReverseProgressPanel, validateReverseBatchSize } from "./ConvertPanel";

describe("ConvertPanel", () => {
  it("renders the three-step conversion workbench", () => {
    const html = renderToStaticMarkup(<ConvertPanel busy={false} runTask={vi.fn()} appendLog={vi.fn()} onSharedSourceChange={vi.fn()} onNavigate={vi.fn()} />);

    expect(html).toContain("CPA / Token 与 Sub2API 互转");
    expect(html).toContain("CPA/Token 合并为 Sub2API");
    expect(html).toContain("Sub2API 拆回 CPA/Token");
    expect(html).toContain("选择来源");
    expect(html).toContain("输出设置");
    expect(html).toContain("执行转换");
    expect(html).toContain("选择文件");
    expect(html).toContain("粘贴 JSON");
    expect(html).toContain("拖入 CPA/Token JSON 或认证目录");
    expect(html).not.toContain("高级输入");
    expect(html).toContain("递归扫描目录");
    expect(html).toContain("高级输出：自动分片");
    expect(html).not.toContain("0 表示不主动分片");
    expect(html).toContain("开始转换");
    expect(html).not.toContain("直接展示整段 JSON");
  });

  it("renders CPA batch directory settings", () => {
    const html = renderToStaticMarkup(
      <ReverseBatchSettings enabled batchSize={300} busy={false} issue="" onEnabledChange={vi.fn()} onBatchSizeChange={vi.fn()} />,
    );

    expect(html).toContain("按批次目录分组");
    expect(html).toContain("一个账号一个 JSON");
    expect(html).toContain("batch-001");
    expect(html).toContain('value="300"');
  });

  it("renders reverse export progress and validates batch size", () => {
    const html = renderToStaticMarkup(
      <ReverseProgressPanel
        progress={{
          task_id: "reverse-1",
          phase: "writing",
          processed: 600,
          total: 80500,
          counts: { generated: 598, written: 598, skipped: 2, batches: 2 },
          message: "正在写入 batch-002",
        }}
      />,
    );

    expect(html).toContain("CPA 反导出进度");
    expect(html).toContain("已处理 600 / 80500");
    expect(html).toContain("已生成 598");
    expect(html).toContain("正在写入 batch-002");
    expect(validateReverseBatchSize(300)).toBe("");
    expect(validateReverseBatchSize(0)).toContain("大于 0");
    expect(validateReverseBatchSize(5001)).toContain("不能超过 5000");
  });
});

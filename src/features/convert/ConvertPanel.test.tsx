import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { ConvertPanel, ReverseProgressPanel, validateReverseBatchSize } from "./ConvertPanel";
import { ConvertOutputSettings } from "./ConvertOutputSettings";
import { ConvertSourceSummary } from "./ConvertSourceSummary";

describe("ConvertPanel", () => {
  it("renders the three-step conversion workbench", () => {
    const html = renderToStaticMarkup(<ConvertPanel busy={false} runTask={vi.fn()} appendLog={vi.fn()} onSharedSourceChange={vi.fn()} onNavigate={vi.fn()} />);

    expect(html).toContain("CPA / Token 与 Sub2API 互转");
    expect(html).toContain("CPA/Token 合并为 Sub2API");
    expect(html).toContain("Sub2API 拆回 CPA/Token");
    expect(html).toContain("选择来源");
    expect(html).toContain("选择输出方式");
    expect(html).toContain("执行转换");
    expect(html).toContain("选择文件");
    expect(html).toContain("粘贴 JSON");
    expect(html).toContain("拖入 CPA/Token JSON 或认证目录");
    expect(html).not.toContain("高级输入");
    expect(html).toContain("包含子目录");
    expect(html).toContain('role="switch"');
    expect(html).toContain("页面 JSON");
    expect(html).toContain("单个 JSON 文件");
    expect(html).toContain("分片 JSON 文件");
    expect(html).not.toContain("留空则");
    expect(html).not.toContain("高级输出：自动分片");
    expect(html).not.toContain("0 表示不主动分片");
    expect(html).toContain("开始转换");
    expect(html).not.toContain("直接展示整段 JSON");
  });

  it("renders only valid output modes for each conversion direction", () => {
    const sharedProps = {
      outputPath: "",
      outputDir: "",
      chunkSize: 300,
      reverseBatchSize: 300,
      busy: false,
      onForwardModeChange: vi.fn(),
      onReverseModeChange: vi.fn(),
      onOutputPathChange: vi.fn(),
      onOutputDirChange: vi.fn(),
      onChunkSizeChange: vi.fn(),
      onReverseBatchSizeChange: vi.fn(),
      onPickOutput: vi.fn(),
    };
    const forwardHtml = renderToStaticMarkup(
      <ConvertOutputSettings {...sharedProps} mode="toSub2api" forwardMode="text" reverseMode="text" />,
    );
    const reverseHtml = renderToStaticMarkup(
      <ConvertOutputSettings {...sharedProps} mode="toCpa" forwardMode="text" reverseMode="text" />,
    );

    expect(forwardHtml).toContain("页面 JSON");
    expect(forwardHtml).toContain("单个 JSON 文件");
    expect(forwardHtml).toContain("分片 JSON 文件");
    expect(forwardHtml).not.toContain("单账号文件");
    expect(reverseHtml).toContain("页面 JSON");
    expect(reverseHtml).toContain("单账号文件");
    expect(reverseHtml).toContain("批次目录");
    expect(reverseHtml).not.toContain("单个 JSON 文件");
  });

  it("renders account-level source validation instead of directory statistics", () => {
    const html = renderToStaticMarkup(
      <ConvertSourceSummary
        mode="toSub2api"
        loading={false}
        error=""
        summary={{
          task: "convert_to_sub2api",
          checked_paths: 0,
          conflicts: [],
          accounts: 98,
          estimated_parts: null,
          source_files: 105,
          source_contents: 0,
          duplicates_skipped: 2,
          skipped_invalid: 5,
          prepared_task_id: null,
        }}
      />,
    );

    expect(html).toContain("来源已解析");
    expect(html).toContain("可转换账号");
    expect(html).toContain(">98<");
    expect(html).toContain("无效跳过");
    expect(html).toContain("重复跳过");
    expect(html).not.toContain("目录分布");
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

import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { OverwriteConfirmDialog } from "./OverwriteConfirmDialog";

describe("OverwriteConfirmDialog", () => {
  it("renders conflict summary and safe default action", () => {
    const html = renderToStaticMarkup(
      <OverwriteConfirmDialog
        summary={{
          task: "split_sub2api",
          checked_paths: 2,
          accounts: null,
          estimated_parts: null,
          source_files: null,
          source_contents: null,
          duplicates_skipped: null,
          skipped_invalid: null,
          prepared_task_id: null,
          conflicts: [
            {
              path: "E:\\out\\chunk-part01.json",
              source: "Sub2API 分片文件",
              exists: true,
              duplicate_in_batch: false,
              overwritable: true,
              message: "文件已存在，继续执行会覆盖",
            },
          ],
        }}
        onCancel={vi.fn()}
        onConfirm={vi.fn()}
      />,
    );

    expect(html).toContain("检测到输出文件冲突");
    expect(html).toContain("1</strong>");
    expect(html).toContain("chunk-part01.json");
    expect(html).toContain("修改路径");
    expect(html).toContain("继续覆盖");
  });

  it("blocks duplicate paths inside the same task", () => {
    const html = renderToStaticMarkup(
      <OverwriteConfirmDialog
        summary={{
          task: "sub2api_to_cpa",
          checked_paths: 2,
          accounts: null,
          estimated_parts: null,
          source_files: null,
          source_contents: null,
          duplicates_skipped: null,
          skipped_invalid: null,
          prepared_task_id: null,
          conflicts: [
            {
              path: "E:\\out\\same@example.com.json",
              source: "CPA/Token 反导出文件",
              exists: false,
              duplicate_in_batch: true,
              overwritable: false,
              message: "本次任务会重复写入同一路径",
            },
          ],
        }}
        onCancel={vi.fn()}
        onConfirm={vi.fn()}
      />,
    );

    expect(html).toContain("不可覆盖的输出冲突");
    expect(html).toContain("无法继续覆盖");
    expect(html).toContain("disabled");
  });

  it("does not render without conflicts", () => {
    const html = renderToStaticMarkup(
      <OverwriteConfirmDialog
        summary={{
          task: "split_sub2api",
          checked_paths: 0,
          conflicts: [],
          accounts: null,
          estimated_parts: null,
          source_files: null,
          source_contents: null,
          duplicates_skipped: null,
          skipped_invalid: null,
          prepared_task_id: null,
        }}
        onCancel={vi.fn()}
        onConfirm={vi.fn()}
      />,
    );

    expect(html).toBe("");
  });
});

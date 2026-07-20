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
          conflicts: [
            {
              path: "E:\\out\\chunk-part01.json",
              source: "Sub2API 分片文件",
              exists: true,
              duplicate_in_batch: false,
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

  it("does not render without conflicts", () => {
    const html = renderToStaticMarkup(
      <OverwriteConfirmDialog
        summary={{ task: "split_sub2api", checked_paths: 0, conflicts: [] }}
        onCancel={vi.fn()}
        onConfirm={vi.fn()}
      />,
    );

    expect(html).toBe("");
  });
});

import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { DropdownButton } from "./DropdownButton";

describe("DropdownButton", () => {
  it("renders a CPAMP style button and open menu items", () => {
    const html = renderToStaticMarkup(
      <DropdownButton
        label="选择认证来源"
        defaultOpen
        items={[
          {
            key: "directory",
            label: "选择文件夹",
            description: "扫描目录内的认证 JSON",
            onSelect: vi.fn(),
          },
          {
            key: "json-file",
            label: "选择 JSON 文件",
            description: "只加载指定认证文件",
            onSelect: vi.fn(),
          },
        ]}
      />,
    );

    expect(html).toContain("dropdown-button");
    expect(html).toContain("aria-expanded=\"true\"");
    expect(html).toContain("role=\"menu\"");
    expect(html).toContain("选择文件夹");
    expect(html).toContain("选择 JSON 文件");
    expect(html).toContain("扫描目录内的认证 JSON");
  });

  it("marks disabled danger menu items without invoking business state", () => {
    const html = renderToStaticMarkup(
      <DropdownButton
        label="更多操作"
        defaultOpen
        items={[
          {
            key: "delete",
            label: "删除",
            tone: "danger",
            disabled: true,
            onSelect: vi.fn(),
          },
        ]}
      />,
    );

    expect(html).toContain("dropdown-item danger");
    expect(html).toContain("disabled");
    expect(html).toContain("删除");
  });
});

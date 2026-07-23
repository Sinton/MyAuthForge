import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { InspectConfig } from "./InspectConfig";
import { InspectPage } from "./InspectPage";
import { authSourceKind, type InspectController } from "./useInspectController";

function controllerMock(path: string): InspectController {
  return {
    state: {
      inputPath: path,
      recursive: true,
      proxy: "",
      concurrency: 8,
      threshold: 100,
      configOpen: true,
      processFilter: "all",
      actionFilter: "all",
      summary: null,
      phase: "idle",
      loadingDirectory: false,
      movingToTrash: false,
      lastRun: "",
    },
    sourceKind: authSourceKind(path),
    setInputPath: vi.fn(),
    setProxy: vi.fn(),
    setConcurrency: vi.fn(),
    setThreshold: vi.fn(),
    setRecursive: vi.fn(),
    toggleConfig: vi.fn(),
    pickAuthSourceDirectory: vi.fn(),
    pickJsonFile: vi.fn(),
  } as unknown as InspectController;
}

describe("inspect auth source selection", () => {
  it("detects JSON files as single-file auth sources", () => {
    expect(authSourceKind("C:\\auth\\person.json")).toBe("file");
    expect(authSourceKind("C:\\auth")).toBe("directory");
  });

  it("renders auth source wording on the inspect page", () => {
    const html = renderToStaticMarkup(<InspectPage runTask={vi.fn()} busy={false} appendLog={vi.fn()} />);

    expect(html).toContain("选择认证来源");
    expect(html).toContain("尚未加载认证来源");
    expect(html).not.toContain("选择认证目录");
  });

  it("disables recursive directory scanning for a single JSON source", () => {
    const html = renderToStaticMarkup(<InspectConfig controller={controllerMock("C:\\auth\\person.json")} />);

    expect(html).toContain("认证来源路径");
    expect(html).toContain("单个 JSON 文件无需扫描子目录");
    expect(html).toContain('role="switch"');
    expect(html).toContain("disabled");
  });
});

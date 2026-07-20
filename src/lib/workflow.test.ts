import { describe, expect, it } from "vitest";
import {
  bestSub2apiSample,
  createSharedSource,
  detectJsonKindFromContent,
  detectJsonKindFromPath,
  detectJsonKindFromScan,
  recommendedConvertMode,
  sourceKindFromPath,
} from "./workflow";

describe("workflow helpers", () => {
  it("detects source kind from path", () => {
    expect(sourceKindFromPath("C:\\auth\\person.json")).toBe("file");
    expect(sourceKindFromPath("C:\\auth")).toBe("directory");
    expect(sourceKindFromPath("")).toBe("unknown");
  });

  it("detects common JSON business types", () => {
    expect(detectJsonKindFromPath("sub2api-account-cpa-all.json")).toBe("sub2api");
    expect(detectJsonKindFromPath("person.k12.json")).toBe("cpa-token");
    expect(detectJsonKindFromContent('{"accounts":[]}')).toBe("sub2api");
    expect(detectJsonKindFromContent('{"access_token":"abc","account_id":"acct"}')).toBe("cpa-token");
    expect(detectJsonKindFromContent('{"hello":true}')).toBe("unknown");
  });

  it("builds recommendations from preflight samples", () => {
    const summary = {
      json_files: 2,
      total_files: 3,
      samples: ["C:\\out\\sub2api-account-cpa-all.json", "C:\\auth\\person.k12.json"],
      by_directory: {},
    };

    expect(detectJsonKindFromScan(summary)).toBe("sub2api");
    expect(bestSub2apiSample(summary.samples)).toContain("sub2api");
    expect(recommendedConvertMode("sub2api")).toBe("toCpa");
    expect(recommendedConvertMode("cpa-token")).toBe("toSub2api");
  });

  it("creates timestamped shared source state", () => {
    const source = createSharedSource({ sourcePath: "C:\\auth", origin: "scan", detectedKind: "cpa-token" });

    expect(source.sourceKind).toBe("directory");
    expect(source.detectedKind).toBe("cpa-token");
    expect(source.updatedAtMs).toBeGreaterThan(0);
  });
});

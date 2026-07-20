import { describe, expect, it } from "vitest";
import { parentDir, trashDirForInput } from "./path";

describe("path helpers", () => {
  it("places the trash directory next to a selected JSON file", () => {
    expect(trashDirForInput("C:\\auth\\person.json")).toBe("C:\\auth\\废纸箱");
  });

  it("keeps directory sources as the trash directory parent", () => {
    expect(trashDirForInput("C:\\auth")).toBe("C:\\auth\\废纸箱");
  });

  it("gets the parent directory from a JSON file path", () => {
    expect(parentDir("C:\\auth\\person.json")).toBe("C:\\auth");
  });
});

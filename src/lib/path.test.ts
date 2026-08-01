import { describe, expect, it } from "vitest";
import { parentDir, pathIdentityKey, trashDirForInput } from "./path";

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

  it("preserves POSIX separators for trash directories", () => {
    expect(trashDirForInput("/Users/demo/auth/person.json")).toBe("/Users/demo/auth/废纸箱");
    expect(trashDirForInput("/Users/demo/auth")).toBe("/Users/demo/auth/废纸箱");
  });

  it("keeps POSIX path casing while normalizing Windows identities", () => {
    expect(pathIdentityKey("C:/Auth/Person.JSON")).toBe("c:\\auth\\person.json");
    expect(pathIdentityKey("/tmp/Auth.json")).not.toBe(pathIdentityKey("/tmp/auth.json"));
  });
});

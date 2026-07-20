import { describe, expect, it } from "vitest";
import { CHECKBOX_RESET_STYLE_GUARD } from "./styleGuards";

describe("style guards", () => {
  it("documents the checkbox reset contract used by option rows", () => {
    expect(CHECKBOX_RESET_STYLE_GUARD).toEqual({
      selector: 'input[type="checkbox"]',
      width: "16px",
      height: "16px",
      minHeight: "0",
      accentColor: "#3f9cff",
      optionLabelDisplay: "inline-flex",
    });
  });
});

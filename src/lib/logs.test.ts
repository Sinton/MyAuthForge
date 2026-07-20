import { describe, expect, it } from "vitest";
import { countLogLevels, formatLogEntries, prepareLogDetail, serializeLogDetail } from "./logs";
import type { AppLogEntry } from "../types";

function logEntry(overrides: Partial<AppLogEntry> = {}): AppLogEntry {
  return {
    id: "log-1",
    level: "info",
    scope: "inspect",
    message: "开始巡检",
    createdAtMs: Date.UTC(2026, 0, 2, 3, 4, 5),
    ...overrides,
  };
}

describe("logs", () => {
  it("counts log levels including all entries", () => {
    const counts = countLogLevels([
      logEntry(),
      logEntry({ id: "log-2", level: "success" }),
      logEntry({ id: "log-3", level: "warning" }),
      logEntry({ id: "log-4", level: "error" }),
    ]);

    expect(counts).toMatchObject({
      all: 4,
      info: 1,
      success: 1,
      warning: 1,
      error: 1,
    });
  });

  it("formats entries for clipboard copy", () => {
    const text = formatLogEntries([
      logEntry({
        level: "warning",
        message: "账号诊断",
        detail: { email: "person@example.com", error_code: "token_invalidated" },
      }),
    ]);

    expect(text).toContain("[2026-01-02T03:04:05.000Z] [warning] 账号诊断");
    expect(text).toContain("person@example.com");
    expect(text).toContain("token_invalidated");
  });

  it("redacts sensitive fields recursively", () => {
    const detail = prepareLogDetail({
      access_token: "access-secret",
      nested: {
        refresh_token: "refresh-secret",
        id_token: "id-secret",
        error_code: "token_invalidated",
      },
    });
    const serialized = serializeLogDetail(detail);

    expect(serialized).toContain("[REDACTED]");
    expect(serialized).toContain("token_invalidated");
    expect(serialized).not.toContain("access-secret");
    expect(serialized).not.toContain("refresh-secret");
    expect(serialized).not.toContain("id-secret");
  });

  it("truncates long detail payloads", () => {
    const detail = prepareLogDetail({ payload: "x".repeat(4000) });
    const serialized = serializeLogDetail(detail);

    expect(serialized.length).toBeLessThan(3400);
    expect(serialized).toContain("日志详情已截断");
  });
});

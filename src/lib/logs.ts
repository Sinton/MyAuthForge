import type { AppLogEntry, LogLevel, LogScope } from "../types";

export const LOG_LEVEL_LABELS: Record<LogLevel | "all", string> = {
  all: "全部",
  info: "信息",
  success: "成功",
  warning: "警告",
  error: "错误",
};

const MAX_DETAIL_LENGTH = 3200;
const MAX_ARRAY_ITEMS = 50;
const MAX_OBJECT_DEPTH = 6;
const REDACTED = "[REDACTED]";
const SENSITIVE_KEY_PATTERN = /^(access[_-]?token|refresh[_-]?token|id[_-]?token|authorization|api[_-]?key|secret|client[_-]?secret|management[_-]?key)$/i;
const SENSITIVE_FIELD_PATTERN =
  /(["']?(?:access[_-]?token|refresh[_-]?token|id[_-]?token|authorization|api[_-]?key|secret|client[_-]?secret|management[_-]?key)["']?\s*[:=]\s*)(["'])?([^"',\s&}]+)/gi;

let logSequence = 0;

export function createAppLogEntry(message: string, level: LogLevel = "info", detail?: unknown, scope: LogScope = "app"): AppLogEntry {
  const createdAtMs = Date.now();
  logSequence += 1;
  return {
    id: `${createdAtMs}-${logSequence}`,
    level,
    scope,
    message,
    detail: prepareLogDetail(detail),
    createdAtMs,
  };
}

export function countLogLevels(entries: AppLogEntry[]) {
  return entries.reduce(
    (counts, entry) => {
      counts.all += 1;
      counts[entry.level] += 1;
      return counts;
    },
    { all: 0, info: 0, success: 0, warning: 0, error: 0 } as Record<LogLevel | "all", number>,
  );
}

export function formatLogEntry(entry: AppLogEntry) {
  const detail = serializeLogDetail(entry.detail);
  return `[${new Date(entry.createdAtMs).toISOString()}] [${entry.level}] ${entry.message}${detail ? ` ${detail}` : ""}`;
}

export function formatLogEntries(entries: AppLogEntry[]) {
  return entries.map(formatLogEntry).join("\n");
}

export function prepareLogDetail(detail: unknown) {
  if (detail === undefined) return undefined;
  const sanitized = sanitizeLogDetail(detail);
  const serialized = serializeLogDetail(sanitized);
  if (serialized.length <= MAX_DETAIL_LENGTH) return sanitized;
  return `${serialized.slice(0, MAX_DETAIL_LENGTH)}\n…日志详情已截断`;
}

export function serializeLogDetail(detail: unknown) {
  if (detail === undefined || detail === null) return "";
  if (typeof detail === "string") return sanitizeSensitiveString(detail);
  try {
    return JSON.stringify(detail, null, 2);
  } catch {
    return String(detail);
  }
}

export function sanitizeLogDetail(detail: unknown, depth = 0, seen = new WeakSet<object>()): unknown {
  if (detail === null || detail === undefined) return detail;
  if (typeof detail === "string") return sanitizeSensitiveString(detail);
  if (typeof detail === "number" || typeof detail === "boolean") return detail;
  if (typeof detail === "bigint") return detail.toString();
  if (detail instanceof Date) return detail.toISOString();
  if (detail instanceof Error) {
    return {
      name: detail.name,
      message: sanitizeSensitiveString(detail.message),
    };
  }
  if (typeof detail !== "object") return String(detail);
  if (seen.has(detail)) return "[Circular]";
  if (depth >= MAX_OBJECT_DEPTH) return "[Max depth reached]";

  seen.add(detail);
  if (Array.isArray(detail)) {
    const items = detail.slice(0, MAX_ARRAY_ITEMS).map((item) => sanitizeLogDetail(item, depth + 1, seen));
    if (detail.length > MAX_ARRAY_ITEMS) items.push(`…已省略 ${detail.length - MAX_ARRAY_ITEMS} 项`);
    return items;
  }

  const result: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(detail)) {
    result[key] = SENSITIVE_KEY_PATTERN.test(key) ? REDACTED : sanitizeLogDetail(value, depth + 1, seen);
  }
  return result;
}

function sanitizeSensitiveString(value: string) {
  return value
    .replace(/Bearer\s+[A-Za-z0-9._~+/=-]+/gi, "Bearer [REDACTED]")
    .replace(SENSITIVE_FIELD_PATTERN, (_match, prefix: string, quote: string | undefined) => `${prefix}${quote ?? ""}${REDACTED}${quote ?? ""}`);
}

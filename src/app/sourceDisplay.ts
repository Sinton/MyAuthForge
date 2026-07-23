import type { SharedSourceState } from "../types";

export function compactPath(value: string) {
  const normalized = value.replace(/\//g, "\\");
  const parts = normalized.split("\\").filter(Boolean);
  if (parts.length <= 3) return normalized;
  return `…\\${parts.slice(-3).join("\\")}`;
}

export function sourceKindLabel(source: SharedSourceState | null) {
  if (source?.sourceKind === "file") return "JSON 文件";
  if (source?.sourceKind === "directory") return "文件夹";
  return "未绑定";
}

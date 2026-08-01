import type { SharedSourceState } from "../types";
import { preferredPathSeparator } from "../lib/path";

export function compactPath(value: string) {
  const parts = value.split(/[\\/]/).filter(Boolean);
  if (parts.length <= 3) return value;
  const separator = preferredPathSeparator(value);
  return `…${separator}${parts.slice(-3).join(separator)}`;
}

export function sourceKindLabel(source: SharedSourceState | null) {
  if (source?.sourceKind === "file") return "JSON 文件";
  if (source?.sourceKind === "directory") return "文件夹";
  return "未绑定";
}

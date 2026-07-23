import type { DetectedJsonKind, SharedSourceState, SourceKind, TabId, WorkflowAction } from "../types";

export function sourceKindFromPath(path: string): SourceKind {
  const value = path.trim();
  if (!value) return "unknown";
  return value.toLowerCase().endsWith(".json") ? "file" : "directory";
}

export function detectJsonKindFromPath(path: string): DetectedJsonKind {
  const value = path.trim().toLowerCase();
  if (!value) return "unknown";
  if (value.includes("sub2api") || value.includes("account-cpa-all") || value.includes("accounts-all")) return "sub2api";
  if (value.includes("token") || value.includes("cpa") || value.includes("k12") || value.includes("auth")) return "cpa-token";
  return "unknown";
}

export function detectJsonKindFromContent(content: string): DetectedJsonKind {
  const text = content.trim();
  if (!text) return "unknown";
  try {
    const value = JSON.parse(text) as unknown;
    if (!value || typeof value !== "object" || Array.isArray(value)) return "unknown";
    const record = value as Record<string, unknown>;
    if (Array.isArray(record.accounts)) return "sub2api";
    if (looksLikeTokenRecord(record)) return "cpa-token";
  } catch {
    return "unknown";
  }
  return "unknown";
}

export function createSharedSource(params: {
  sourcePath: string;
  origin: TabId | "app";
  sourceKind?: SourceKind;
  detectedKind?: DetectedJsonKind;
}): SharedSourceState {
  const sourceKind = params.sourceKind ?? sourceKindFromPath(params.sourcePath);
  return {
    sourcePath: params.sourcePath,
    sourceKind,
    detectedKind: params.detectedKind ?? detectJsonKindFromPath(params.sourcePath),
    origin: params.origin,
    updatedAtMs: Date.now(),
  };
}

export function detectedKindLabel(kind: DetectedJsonKind) {
  switch (kind) {
    case "sub2api":
      return "Sub2API 候选";
    case "cpa-token":
      return "CPA/Token 候选";
    default:
      return "未知 JSON";
  }
}

export function recommendedConvertMode(kind: DetectedJsonKind): "toSub2api" | "toCpa" | null {
  if (kind === "sub2api") return "toCpa";
  if (kind === "cpa-token") return "toSub2api";
  return null;
}

export function buildWorkflowActions(actions: WorkflowAction[]) {
  return actions.filter(Boolean);
}

function looksLikeTokenRecord(record: Record<string, unknown>) {
  const tokenKeys = ["access_token", "refresh_token", "id_token", "rt", "account_id", "chatgpt_account_id"];
  if (tokenKeys.some((key) => typeof record[key] === "string")) return true;
  const provider = normalizeString(record.provider ?? record.type);
  return provider === "codex" || provider === "openai" || provider === "oauth";
}

function normalizeString(value: unknown) {
  return typeof value === "string" ? value.trim().toLowerCase() : "";
}

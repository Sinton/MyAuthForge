import { MAX_CHUNK_SIZE } from "../../lib/constants";
import type {
  SingleJsonSource,
  SplitRequest,
  Sub2apiPreviewSummary,
  TaskIssue,
  TaskProgressEvent,
} from "../../types";

export type SplitSourceMode = "path" | "inline";

export type SplitDraft = {
  sourceMode: SplitSourceMode;
  inputPath: string;
  jsonContent: string;
  prefix: string;
  chunkSize: number;
};

export function splitSource(draft: Pick<SplitDraft, "sourceMode" | "inputPath" | "jsonContent">): SingleJsonSource {
  return draft.sourceMode === "path"
    ? { kind: "file", path: draft.inputPath }
    : { kind: "inline", content: draft.jsonContent };
}

export function buildSplitRequest(
  draft: SplitDraft,
  options: {
    overwriteExisting?: boolean;
    taskId?: string;
    preparedTaskId?: string | null;
  } = {},
): SplitRequest {
  return {
    task_id: options.taskId ?? null,
    prepared_task_id: options.preparedTaskId ?? null,
    source: splitSource(draft),
    output: draft.prefix.trim() ? { kind: "files", prefix: draft.prefix.trim() } : { kind: "memory" },
    chunk_size: draft.chunkSize,
    overwrite_existing: options.overwriteExisting ?? false,
  };
}

export function validateChunkSize(value: number) {
  if (!Number.isFinite(value) || !Number.isInteger(value) || value <= 0) return "每片账号数必须是大于 0 的整数。";
  if (value > MAX_CHUNK_SIZE) return `每片账号数不能超过 ${MAX_CHUNK_SIZE}。`;
  return "";
}

export function deriveSplitOutputPrefix(inputPath: string) {
  return inputPath.trim().replace(/\.json$/i, "");
}

export function createSplitTaskId(prefix: string) {
  return `${prefix}-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

export function initialSplitProgress(taskId: string): TaskProgressEvent {
  return {
    task_id: taskId,
    phase: "starting",
    processed: 0,
    total: 0,
    counts: {},
    message: "准备读取 Sub2API JSON",
  };
}

export function previewIssues(preview: Sub2apiPreviewSummary, validationIssue: string): TaskIssue[] {
  const issues = preview.issues.map(
    (message) =>
      ({
        message,
        tone: message.includes("失败") || message.includes("缺少") ? "error" : "warning",
      }) satisfies TaskIssue,
  );
  if (validationIssue) issues.unshift({ message: validationIssue, tone: "error" });
  return issues;
}

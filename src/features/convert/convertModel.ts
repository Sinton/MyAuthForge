import { MAX_CHUNK_SIZE } from "../../lib/constants";
import { pathIdentityKey } from "../../lib/path";
import { clientStorage } from "../../platform/client";
import type {
  ConvertOutput,
  ConvertOutputPreferences,
  ConvertSource,
  ConvertSummary,
  ForwardOutputMode,
  ReverseOutput,
  ReverseOutputMode,
  ReverseSummary,
  SharedSourceState,
  SingleJsonSource,
  TaskProgressEvent,
} from "../../types";
import type { ConvertMode, ConvertSourceItem, ConvertSourceKind, ConvertSourceMode } from "./ConvertSourcePicker";

const OUTPUT_PREFERENCES_STORAGE_KEY = "sub2api-forge.convert.output-preferences";

export function validateOutputPreferences(mode: ConvertMode, preferences: ConvertOutputPreferences) {
  if (mode === "toSub2api") {
    if (preferences.forwardMode === "text") return "";
    if (!preferences.outputPath.trim()) return preferences.forwardMode === "single_file" ? "请选择 Sub2API 输出文件。" : "请选择分片文件保存位置。";
    if (preferences.forwardMode === "chunked_files" && (!Number.isInteger(preferences.chunkSize) || preferences.chunkSize < 1 || preferences.chunkSize > MAX_CHUNK_SIZE)) {
      return `每片账号数必须是 1-${MAX_CHUNK_SIZE} 的整数。`;
    }
    return "";
  }

  if (preferences.reverseMode === "text") return "";
  if (!preferences.outputDir.trim()) return "请选择 CPA/Token 输出目录。";
  return preferences.reverseMode === "batched_directories" ? validateReverseBatchSize(preferences.reverseBatchSize) : "";
}

export function loadOutputPreferences(): ConvertOutputPreferences {
  const defaults: ConvertOutputPreferences = {
    forwardMode: "text",
    reverseMode: "text",
    outputPath: "",
    outputDir: "",
    chunkSize: MAX_CHUNK_SIZE,
    reverseBatchSize: MAX_CHUNK_SIZE,
  };
  try {
    const stored = JSON.parse(clientStorage.get(OUTPUT_PREFERENCES_STORAGE_KEY) ?? "null") as Partial<ConvertOutputPreferences> | null;
    if (!stored) return defaults;
    return {
      forwardMode: isForwardOutputMode(stored.forwardMode) ? stored.forwardMode : defaults.forwardMode,
      reverseMode: isReverseOutputMode(stored.reverseMode) ? stored.reverseMode : defaults.reverseMode,
      outputPath: typeof stored.outputPath === "string" ? stored.outputPath : "",
      outputDir: typeof stored.outputDir === "string" ? stored.outputDir : "",
      chunkSize: validInteger(stored.chunkSize, 1, MAX_CHUNK_SIZE) ? stored.chunkSize : defaults.chunkSize,
      reverseBatchSize: validInteger(stored.reverseBatchSize, 1, 5000) ? stored.reverseBatchSize : defaults.reverseBatchSize,
    };
  } catch {
    return defaults;
  }
}

export function saveOutputPreferences(preferences: ConvertOutputPreferences) {
  clientStorage.set(OUTPUT_PREFERENCES_STORAGE_KEY, JSON.stringify(preferences));
}

export function convertSourceItem(path: string, kind?: SharedSourceState["sourceKind"]): ConvertSourceItem {
  let sourceKind: ConvertSourceKind = isJsonPath(path) ? "file" : "unknown";
  if (kind === "file" || kind === "directory") sourceKind = kind;
  return { path: path.trim(), kind: sourceKind };
}

export function dedupeSources(sources: ConvertSourceItem[]) {
  const seen = new Set<string>();
  return sources.filter((source) => {
    const key = pathIdentityKey(source.path);
    if (!key || seen.has(key)) return false;
    seen.add(key);
    return true;
  });
}

export function validateFileSources(mode: ConvertMode, sources: ConvertSourceItem[]) {
  if (mode === "toCpa" && sources.length > 1) return "Sub2API → CPA/Token 每次只能处理一个 JSON 文件。";
  if (mode === "toCpa" && sources.some((source) => source.kind !== "file" || !isJsonPath(source.path))) return "反向转换只接受单个 .json 文件。";
  if (mode === "toSub2api" && sources.some((source) => source.kind === "file" && !isJsonPath(source.path))) return "CPA 文件来源只接受 .json 文件；目录可以直接添加。";
  return "";
}

export function isJsonPath(path: string) {
  return path.trim().toLowerCase().endsWith(".json");
}

export function convertSource(sourceMode: ConvertSourceMode, sources: ConvertSourceItem[], jsonContent: string, recursive: boolean): ConvertSource {
  if (sourceMode === "inline") return { kind: "inline", contents: [{ name: "inline.json", content: jsonContent }] };
  return { kind: "files", paths: sources.map((source) => source.path), recursive };
}

export function singleJsonSource(sourceMode: ConvertSourceMode, inputPath: string, jsonContent: string): SingleJsonSource {
  return sourceMode === "inline" ? { kind: "inline", content: jsonContent } : { kind: "file", path: inputPath };
}

export function convertOutput(mode: ForwardOutputMode, outputPath: string, chunkSize: number): ConvertOutput {
  if (mode === "single_file") return { kind: "single_file", path: outputPath.trim() };
  if (mode === "chunked_files") return { kind: "chunked_files", prefix: outputPath.trim().replace(/\.json$/i, ""), chunk_size: chunkSize };
  return { kind: "text" };
}

export function reverseOutput(mode: ReverseOutputMode, outputDir: string, batchSize: number): ReverseOutput {
  if (mode === "per_account_files") return { kind: "per_account_files", directory: outputDir.trim() };
  if (mode === "batched_directories") return { kind: "batched_directories", directory: outputDir.trim(), batch_size: batchSize };
  return { kind: "text" };
}

export function validateReverseBatchSize(value: number) {
  if (!Number.isInteger(value) || value < 1) return "每批账号数必须是大于 0 的整数。";
  if (value > 5000) return "每批账号数不能超过 5000。";
  return "";
}

export function createConvertTaskId(prefix: string) {
  return `${prefix}-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

export function initialConvertProgress(taskId: string, message: string): TaskProgressEvent {
  return {
    task_id: taskId,
    phase: "starting",
    processed: 0,
    total: 0,
    counts: {},
    message,
  };
}

export function isConvertSummary(summary: ConvertSummary | ReverseSummary): summary is ConvertSummary {
  return "input_files" in summary;
}

export function convertLogDetail(summary: ConvertSummary | ReverseSummary) {
  if (isConvertSummary(summary)) {
    return {
      accounts: summary.accounts,
      input_files: summary.input_files,
      input_contents: summary.input_contents,
      duplicates_skipped: summary.duplicates_skipped,
      skipped_invalid: summary.skipped_invalid,
      output_path: summary.output_path,
      part_files: summary.part_files.length,
      issues: summary.issues.length,
    };
  }
  return {
    accounts: summary.accounts,
    written: summary.written,
    skipped: summary.skipped,
    output_dir: summary.output_dir,
    batch_size: summary.batch_size,
    batches: summary.batches,
    memory_files: summary.files.length,
  };
}

function isForwardOutputMode(value: unknown): value is ForwardOutputMode {
  return value === "text" || value === "single_file" || value === "chunked_files";
}

function isReverseOutputMode(value: unknown): value is ReverseOutputMode {
  return value === "text" || value === "per_account_files" || value === "batched_directories";
}

function validInteger(value: unknown, min: number, max: number): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= min && value <= max;
}

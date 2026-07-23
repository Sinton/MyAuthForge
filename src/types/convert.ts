import type { NamedJsonContent } from "./common";

export type ForwardOutputMode = "text" | "single_file" | "chunked_files";
export type ReverseOutputMode = "text" | "per_account_files" | "batched_directories";

export type ConvertOutputPreferences = {
  forwardMode: ForwardOutputMode;
  reverseMode: ReverseOutputMode;
  outputPath: string;
  outputDir: string;
  chunkSize: number;
  reverseBatchSize: number;
};

export type ConvertRequest = {
  input_paths: string[];
  json_contents: NamedJsonContent[];
  recursive: boolean;
  output_path?: string | null;
  chunk_size?: number | null;
  output_prefix?: string | null;
  overwrite_existing?: boolean | null;
};

export type ConvertSummary = {
  input_files: number;
  input_contents: number;
  accounts: number;
  duplicates_skipped: number;
  skipped_invalid: number;
  issues: string[];
  output_path?: string | null;
  json_text?: string | null;
  part_files: string[];
  part_texts: NamedJsonContent[];
};

export type ReverseRequest = {
  input_path?: string | null;
  json_content?: string | null;
  output_dir?: string | null;
  batch_size?: number | null;
  task_id?: string | null;
  overwrite_existing?: boolean | null;
};

export type ReverseSummary = {
  accounts: number;
  written: number;
  skipped: number;
  output_dir?: string | null;
  files: NamedJsonContent[];
  batch_size?: number | null;
  batches: number;
  batch_directories: string[];
};

export type SplitRequest = {
  input_path?: string | null;
  json_content?: string | null;
  chunk_size: number;
  output_prefix?: string | null;
  overwrite_existing?: boolean | null;
};

export type SplitSummary = {
  accounts: number;
  chunk_size: number;
  part_files: string[];
  part_texts: NamedJsonContent[];
};

export type PreviewSub2apiRequest = {
  input_path?: string | null;
  json_content?: string | null;
  chunk_size: number;
  output_prefix?: string | null;
};

export type Sub2apiPreviewSummary = {
  accounts: number;
  chunk_size: number;
  estimated_parts: number;
  source: "file" | "inline" | "none" | string;
  output_prefix?: string | null;
  issues: string[];
};

export type TaskIssue = {
  message: string;
  tone?: "warning" | "error";
};

export type TaskFileItem = {
  name?: string;
  path?: string;
  content?: string;
};

export type OutputConflictRequest = {
  task: "convert_to_sub2api" | "sub2api_to_cpa" | "split_sub2api" | "convert" | "reverse" | "split";
  convert?: ConvertRequest | null;
  reverse?: ReverseRequest | null;
  split?: SplitRequest | null;
};

export type OutputConflictItem = {
  path: string;
  source: string;
  exists: boolean;
  duplicate_in_batch: boolean;
  message: string;
};

export type OutputConflictSummary = {
  task: string;
  checked_paths: number;
  conflicts: OutputConflictItem[];
  accounts?: number | null;
  estimated_parts?: number | null;
  source_files?: number | null;
  source_contents?: number | null;
  duplicates_skipped?: number | null;
  skipped_invalid?: number | null;
};

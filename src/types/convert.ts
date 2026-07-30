export type {
  ConvertOutput,
  ConvertRequest,
  ConvertSource,
  ConvertSummary,
  OutputConflictItem,
  OutputConflictOperation,
  OutputConflictRequest,
  OutputConflictSummary,
  PreviewSub2apiRequest,
  ReverseOutput,
  ReverseRequest,
  ReverseSummary,
  SingleJsonSource,
  SplitOutput,
  SplitRequest,
  SplitSummary,
  Sub2apiPreviewSummary,
} from "../generated/tauri-contract";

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

export type TaskIssue = {
  message: string;
  tone?: "warning" | "error";
};

export type TaskFileItem = {
  name?: string;
  path?: string;
  content?: string;
};

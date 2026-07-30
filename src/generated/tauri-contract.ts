// This file is generated from Rust protocol types. Do not edit manually.
// Run `pnpm generate:protocol` after changing a Tauri request, response, event, or error.

export type NamedJsonContent = { name: string, content: string, };

export type ConvertSource = { "kind": "files", paths: Array<string>, recursive: boolean, } | { "kind": "inline", contents: Array<NamedJsonContent>, };

export type SingleJsonSource = { "kind": "file", path: string, } | { "kind": "inline", content: string, };

export type ConvertOutput = { "kind": "text" } | { "kind": "single_file", path: string, } | { "kind": "chunked_files", prefix: string, chunk_size: number, };

export type ReverseOutput = { "kind": "text" } | { "kind": "per_account_files", directory: string, } | { "kind": "batched_directories", directory: string, batch_size: number, };

export type SplitOutput = { "kind": "memory" } | { "kind": "files", prefix: string, };

export type AuthRegistryRequest = { input_path: string, recursive: boolean, task_id?: string | null, batch_size?: number | null, };

export type ConvertRequest = { task_id?: string | null, prepared_task_id?: string | null, input_paths?: Array<string> | null, json_contents?: Array<NamedJsonContent> | null, recursive?: boolean | null, output_path?: string | null, chunk_size?: number | null, output_prefix?: string | null, overwrite_existing?: boolean | null, source?: ConvertSource | null, output?: ConvertOutput | null, };

export type ReverseRequest = { input_path?: string | null, json_content?: string | null, output_dir?: string | null, batch_size?: number | null, task_id?: string | null, prepared_task_id?: string | null, overwrite_existing?: boolean | null, source?: SingleJsonSource | null, output?: ReverseOutput | null, };

export type SplitRequest = { task_id?: string | null, prepared_task_id?: string | null, input_path?: string | null, json_content?: string | null, chunk_size: number, output_prefix?: string | null, overwrite_existing?: boolean | null, source?: SingleJsonSource | null, output?: SplitOutput | null, };

export type PreviewSub2apiRequest = { task_id?: string | null, prepared_task_id?: string | null, input_path?: string | null, json_content?: string | null, chunk_size: number, output_prefix?: string | null, source?: SingleJsonSource | null, };

export type OutputConflictOperation = { "kind": "convert_to_sub2api", "request": ConvertRequest } | { "kind": "sub2api_to_cpa", "request": ReverseRequest } | { "kind": "split_sub2api", "request": SplitRequest };

export type OutputConflictRequest = { task_id?: string | null, task?: string | null, convert?: ConvertRequest | null, reverse?: ReverseRequest | null, split?: SplitRequest | null, operation?: OutputConflictOperation | null, };

export type InspectRequest = { input_paths: Array<string>, json_contents: Array<NamedJsonContent>, recursive: boolean, proxy?: string | null, timeout_secs?: number | null, concurrency?: number | null, threshold_percent?: number | null, task_id?: string | null, batch_size?: number | null, stream_results_only?: boolean | null, emit_result_batches?: boolean | null, };

export type InspectProcessFilter = "all" | "needs" | "ok";

export type InspectActionFilter = "all" | "pending" | "relogin" | "delete" | "disable" | "enable" | "keep" | "review";

export type InspectResultPageRequest = { task_id: string, page: number, page_size: number, process_filter?: InspectProcessFilter | null, action_filter?: InspectActionFilter | null, };

export type InspectBulkPreviewRequest = { task_id: string, process_filter?: InspectProcessFilter | null, action_filter: InspectActionFilter, };

export type InspectBulkMoveRequest = { task_id: string, process_filter?: InspectProcessFilter | null, action_filter: InspectActionFilter, trash_dir: string, expected_count: number, selection_token: string, };

export type TrashMoveRequest = { paths: Array<string>, trash_dir: string, };

export type ConvertSummary = { input_files: number, input_contents: number, accounts: number, duplicates_skipped: number, skipped_invalid: number, issues: Array<string>, output_path: string | null, json_text: string | null, part_files: Array<string>, part_texts: Array<NamedJsonContent>, };

export type ReverseSummary = { accounts: number, written: number, skipped: number, output_dir: string | null, files: Array<NamedJsonContent>, batch_size: number | null, batches: number, batch_directories: Array<string>, };

export type SplitSummary = { accounts: number, chunk_size: number, part_files: Array<string>, part_texts: Array<NamedJsonContent>, };

export type Sub2apiPreviewSummary = { prepared_task_id: string | null, accounts: number, chunk_size: number, estimated_parts: number, source: string, output_prefix: string | null, issues: Array<string>, };

export type OutputConflictItem = { path: string, source: string, exists: boolean, duplicate_in_batch: boolean, overwritable: boolean, message: string, };

export type OutputConflictSummary = { task: string, checked_paths: number, conflicts: Array<OutputConflictItem>, accounts: number | null, estimated_parts: number | null, source_files: number | null, source_contents: number | null, duplicates_skipped: number | null, skipped_invalid: number | null, prepared_task_id: string | null, };

export type InspectResult = { auth_index: string, name: string, provider: string, email: string, account_id: string, source: string, path: string, size: number, modtime: string, status: string, status_message: string, disabled: boolean, unavailable: boolean, account_type: string | null, plan_type: string | null, account: string | null, last_refresh: string | null, expires_at: string | null, group: string, used_percent: number | null, primary_used_percent: number | null, primary_reset_at: string | null, secondary_used_percent: number | null, secondary_reset_at: string | null, reason: string, status_code: number | null, refresh_status: string | null, refresh_message: string | null, error_type: string | null, error_code: string | null, diagnostic_message: string | null, raw_response: string | null, };

export type InspectSummary = { total: number, results: Array<InspectResult>, counts: { [key in string]: number }, };

export type InspectResultPage = { task_id: string, page: number, page_size: number, total: number, unfiltered_total: number, total_pages: number, counts: { [key in string]: number }, results: Array<InspectResult>, };

export type InspectBulkPreview = { task_id: string, process_filter: InspectProcessFilter, action_filter: InspectActionFilter, matching_results: number, movable_files: number, skipped_results: number, sample_accounts: Array<string>, selection_token: string, };

export type TaskPerformanceMetrics = { elapsed_ms: number, throughput_per_second: number, progress_events: number, result_batches: number, peak_active: number, peak_queued: number, phase_durations_ms: { [key in string]: number }, };

export type TaskProgressEvent = { task_id: string, phase: string, processed: number, total: number, counts: { [key in string]: number }, message: string, performance?: TaskPerformanceMetrics, };

export type InspectResultBatchEvent = { task_id: string, processed: number, total: number, counts: { [key in string]: number }, results: Array<InspectResult>, message: string, };

export type TrashMoveItem = { source: string, destination: string | null, status: string, message: string, };

export type TrashMoveSummary = { requested: number, moved: number, skipped: number, trash_dir: string, results: Array<TrashMoveItem>, };

export type AuthFileRecord = { auth_index: string, name: string, provider: string, email: string, account_id: string, status: string, status_message: string, disabled: boolean, unavailable: boolean, source: string, path: string, size: number, modtime: string, account_type: string | null, plan_type: string | null, account: string | null, last_refresh: string | null, expires_at: string | null, };

export type TaskKind = "auth_registry" | "inspect" | "reverse" | "convert" | "split" | "preflight" | "preview";

export type TaskStatus = "running" | "cancelling" | "completed" | "failed" | "cancelled";

export type TaskOutcome = { summary: Record<string, unknown>, result_ref: string | null, };

export type TaskSnapshot = { task_id: string, kind: TaskKind, status: TaskStatus, phase: string, processed: number, total: number, counts: { [key in string]: number }, message: string, started_at: string, updated_at: string, performance: TaskPerformanceMetrics, outcome: TaskOutcome | null, };

export type ErrorCategory = "validation" | "not_found" | "conflict" | "network" | "io" | "task" | "cancelled" | "internal";

export type CommandError = { code: string, category: ErrorCategory, message: string, retryable: boolean, };

export type ProtocolManifest = { version: number, commands: Array<string>, events: Array<string>, };

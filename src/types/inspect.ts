import type { NamedJsonContent } from "./common";

export type AuthRegistryRequest = {
  input_path: string;
  recursive: boolean;
  task_id?: string | null;
  batch_size?: number | null;
};

export type InspectPhase = "idle" | "loaded" | "inspecting" | "inspected";
export type ProcessFilter = "all" | "needs" | "ok";
export type RecommendationKey = "pending" | "relogin" | "delete" | "disable" | "enable" | "keep" | "review";
export type ActionFilter = "all" | RecommendationKey;

export type InspectResult = {
  auth_index: string;
  name: string;
  provider: string;
  email: string;
  account_id: string;
  source: string;
  path: string;
  size: number;
  modtime: string;
  status: string;
  status_message: string;
  disabled: boolean;
  unavailable: boolean;
  account_type?: string | null;
  plan_type?: string | null;
  account?: string | null;
  last_refresh?: string | null;
  expires_at?: string | null;
  group: string;
  used_percent?: number | null;
  primary_used_percent?: number | null;
  primary_reset_at?: string | null;
  secondary_used_percent?: number | null;
  secondary_reset_at?: string | null;
  reason: string;
  status_code?: number | null;
  refresh_status?: string | null;
  refresh_message?: string | null;
  error_type?: string | null;
  error_code?: string | null;
  diagnostic_message?: string | null;
  raw_response?: string | null;
};

export type InspectSummary = {
  total: number;
  results: InspectResult[];
  counts: Record<string, number>;
};

export type InspectRequest = {
  input_paths: string[];
  json_contents: NamedJsonContent[];
  recursive: boolean;
  proxy?: string | null;
  timeout_secs?: number | null;
  concurrency?: number | null;
  threshold_percent?: number | null;
  task_id?: string | null;
  batch_size?: number | null;
  stream_results_only?: boolean | null;
  emit_result_batches?: boolean | null;
};

export type InspectResultPageRequest = {
  task_id: string;
  page: number;
  page_size: number;
  process_filter?: ProcessFilter | null;
  action_filter?: ActionFilter | null;
};

export type InspectResultPage = {
  task_id: string;
  page: number;
  page_size: number;
  total: number;
  unfiltered_total: number;
  total_pages: number;
  counts: Record<string, number>;
  results: InspectResult[];
};

export type TaskProgressEvent = {
  task_id: string;
  phase: string;
  processed: number;
  total: number;
  counts: Record<string, number>;
  message: string;
};

export type InspectResultBatchEvent = {
  task_id: string;
  processed: number;
  total: number;
  counts: Record<string, number>;
  results: InspectResult[];
  message: string;
};

export type InspectTaskProgress = TaskProgressEvent & {
  kind: "auth-registry" | "inspect";
};

export type TrashMoveRequest = {
  paths: string[];
  trash_dir: string;
};

export type TrashMoveSummary = {
  requested: number;
  moved: number;
  skipped: number;
  trash_dir: string;
  results: Array<{
    source: string;
    destination?: string | null;
    status: string;
    message: string;
  }>;
};

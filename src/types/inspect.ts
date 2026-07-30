import type { InspectActionFilter, InspectProcessFilter, TaskProgressEvent } from "../generated/tauri-contract";

export type {
  AuthRegistryRequest,
  InspectBulkMoveRequest,
  InspectBulkPreview,
  InspectBulkPreviewRequest,
  InspectRequest,
  InspectResult,
  InspectResultBatchEvent,
  InspectResultPage,
  InspectResultPageRequest,
  InspectSummary,
  TaskProgressEvent,
  TrashMoveRequest,
  TrashMoveSummary,
} from "../generated/tauri-contract";

export type InspectPhase = "idle" | "loaded" | "inspecting" | "inspected";
export type ProcessFilter = InspectProcessFilter;
export type ActionFilter = InspectActionFilter;
export type RecommendationKey = Exclude<InspectActionFilter, "all">;

export type InspectTaskProgress = TaskProgressEvent & {
  kind: "auth-registry" | "inspect";
};

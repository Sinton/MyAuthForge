import type { ReactNode } from "react";
import type { ScanSummary } from "./scan";
import type { TabId } from "./navigation";

export type SourceKind = "directory" | "file" | "inline" | "unknown";
export type DetectedJsonKind = "sub2api" | "cpa-token" | "unknown";

export type SharedSourceSummary = {
  jsonFiles?: number;
  totalFiles?: number;
  directories?: number;
  samples?: string[];
};

export type SharedSourceState = {
  sourcePath: string;
  sourceKind: SourceKind;
  detectedKind: DetectedJsonKind;
  sourceSummary?: SharedSourceSummary;
  origin: TabId | "app";
  updatedAtMs: number;
};

export type WorkflowAction = {
  key: string;
  label: string;
  description?: string;
  icon?: ReactNode;
  tone?: "default" | "primary" | "danger";
  disabled?: boolean;
  onSelect: () => void | Promise<void>;
};

export type WorkflowNavigate = (tab: TabId, source?: SharedSourceState | null) => void;
export type SharedSourceSetter = (source: SharedSourceState | null) => void;

export type ScanWorkflowSummary = Pick<ScanSummary, "json_files" | "total_files" | "samples" | "by_directory">;

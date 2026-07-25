export type TaskKind = "auth_registry" | "inspect" | "reverse" | "convert" | "split" | "preflight" | "preview";
export type TaskStatus = "running" | "cancelling" | "completed" | "failed" | "cancelled";

export type TaskOutcome = {
  summary: Record<string, unknown>;
  result_ref?: string | null;
};

export type TaskSnapshot = {
  task_id: string;
  kind: TaskKind;
  status: TaskStatus;
  phase: string;
  processed: number;
  total: number;
  counts: Record<string, number>;
  message: string;
  started_at: string;
  updated_at: string;
  outcome?: TaskOutcome | null;
};

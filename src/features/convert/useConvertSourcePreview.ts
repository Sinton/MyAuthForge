import { useEffect, useState } from "react";
import { checkOutputConflicts } from "../../api/conversion";
import { cancelTask } from "../../api/tasks";
import type { OutputConflictRequest, OutputConflictSummary } from "../../types";
import { convertSource, createConvertTaskId, singleJsonSource } from "./convertModel";
import type { ConvertDraftController } from "./useConvertDraft";

export function useConvertSourcePreview(draft: ConvertDraftController) {
  const [summary, setSummary] = useState<OutputConflictSummary | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    let disposed = false;
    setSummary(null);
    setError("");
    setLoading(false);
    if (!draft.sourceReady) return;

    const taskId = createConvertTaskId("source-preview");
    let taskStarted = false;
    const timer = setTimeout(() => {
      taskStarted = true;
      setLoading(true);
      void checkOutputConflicts(sourcePreviewRequest(draft, taskId))
        .then((result) => {
          if (!disposed) setSummary(result);
        })
        .catch((reason) => {
          if (!disposed) setError(errorMessageOf(reason));
        })
        .finally(() => {
          if (!disposed) setLoading(false);
        });
    }, draft.sourceMode === "inline" ? 600 : 0);

    return () => {
      disposed = true;
      clearTimeout(timer);
      if (taskStarted) void cancelTask(taskId).catch(() => undefined);
    };
  }, [
    draft.inputSources,
    draft.jsonContent,
    draft.mode,
    draft.primarySourcePath,
    draft.recursive,
    draft.sourceMode,
    draft.sourceReady,
  ]);

  return { summary, loading, error };
}

function sourcePreviewRequest(draft: ConvertDraftController, taskId: string): OutputConflictRequest {
  if (draft.mode === "toSub2api") {
    return {
      task_id: taskId,
      operation: {
        kind: "convert_to_sub2api",
        request: {
          source: convertSource(draft.sourceMode, draft.inputSources, draft.jsonContent, draft.recursive),
          output: { kind: "text" },
          overwrite_existing: false,
        },
      },
    };
  }
  return {
    task_id: taskId,
    operation: {
      kind: "sub2api_to_cpa",
      request: {
        source: singleJsonSource(draft.sourceMode, draft.primarySourcePath, draft.jsonContent),
        output: { kind: "text" },
        task_id: null,
        overwrite_existing: false,
      },
    },
  };
}

function errorMessageOf(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

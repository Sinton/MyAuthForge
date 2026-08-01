import { useEffect, useState } from "react";
import {
  cancelTask,
  checkOutputConflicts,
  listenPreflightProgress,
  listenSplitProgress,
  previewSub2api,
  splitSub2api,
} from "../../api/tauri";
import { latestActiveTask, taskSnapshotToProgress } from "../../lib/tasks";
import { createSharedSource } from "../../lib/workflow";
import type {
  OutputConflictSummary,
  RunTask,
  SharedSourceSetter,
  SplitSummary,
  Sub2apiPreviewSummary,
  TaskProgressEvent,
  TaskSnapshot,
} from "../../types";
import {
  buildSplitRequest,
  createSplitTaskId,
  initialSplitProgress,
  splitSource,
} from "./splitModel";
import type { SplitDraftController } from "./useSplitDraft";

export type ActiveSplitProgress = {
  kind: "split" | "preflight";
  progress: TaskProgressEvent;
};

type UseSplitExecutionOptions = {
  busy: boolean;
  runTask: RunTask;
  backendTasks?: TaskSnapshot[];
  onSharedSourceChange: SharedSourceSetter;
  draft: SplitDraftController;
};

export function useSplitExecution({ busy, runTask, backendTasks, onSharedSourceChange, draft }: UseSplitExecutionOptions) {
  const [preview, setPreview] = useState<Sub2apiPreviewSummary | null>(null);
  const [summary, setSummary] = useState<SplitSummary | null>(null);
  const [errorMessage, setErrorMessage] = useState("");
  const [overwriteSummary, setOverwriteSummary] = useState<OutputConflictSummary | null>(null);
  const [taskProgress, setTaskProgress] = useState<ActiveSplitProgress | null>(null);

  const recoveredTask = latestActiveTask(backendTasks, ["split", "preflight"]);
  const visibleTaskProgress = taskProgress ?? (recoveredTask
    ? {
        kind: recoveredTask.kind === "preflight" ? "preflight" as const : "split" as const,
        progress: taskSnapshotToProgress(recoveredTask),
      }
    : null);

  useEffect(() => {
    setPreview(null);
    setSummary(null);
    setErrorMessage("");
    setOverwriteSummary(null);
  }, [draft.revision]);

  const refreshPreview = async () => {
    if (!draft.sourceReady || busy) return;
    setErrorMessage("");
    try {
      const result = await runTask(
        "Sub2API 分片预览",
        () => previewSub2api({
          task_id: createSplitTaskId("preview"),
          prepared_task_id: preview?.prepared_task_id ?? null,
          source: splitSource(draft.draft),
          chunk_size: draft.chunkSize,
          output_prefix: draft.prefix.trim() || null,
        }),
        "split",
      );
      if (result) setPreview(result);
    } catch (error) {
      setErrorMessage(errorMessageOf(error));
    }
  };

  const runSplit = async (overwriteExisting = false, preparedTaskId?: string | null) => {
    setErrorMessage("");
    const taskId = createSplitTaskId("split");
    setTaskProgress({ kind: "split", progress: initialSplitProgress(taskId) });
    let unlisten = () => {};
    try {
      unlisten = await listenSplitProgress((progress) => {
        if (progress.task_id === taskId) setTaskProgress({ kind: "split", progress });
      });
      const result = await runTask(
        "Sub2API 分片",
        () => splitSub2api(buildSplitRequest(draft.draft, {
          overwriteExisting,
          taskId,
          preparedTaskId: preparedTaskId ?? preview?.prepared_task_id ?? null,
        })),
        "split",
      );
      if (!result) return;
      setSummary(result);
      const firstOutput = result.part_files[0];
      if (firstOutput) {
        onSharedSourceChange(createSharedSource({
          sourcePath: firstOutput,
          origin: "split",
          sourceKind: "file",
          detectedKind: "sub2api",
        }));
      }
    } catch (error) {
      setErrorMessage(errorMessageOf(error));
    } finally {
      unlisten();
      setTaskProgress(null);
    }
  };

  const prepareExecute = async () => {
    if (!draft.canExecute || busy) return;
    setErrorMessage("");
    const taskId = createSplitTaskId("split-preflight");
    setTaskProgress({ kind: "preflight", progress: initialSplitProgress(taskId) });
    let unlisten = () => {};
    try {
      unlisten = await listenPreflightProgress((progress) => {
        if (progress.task_id === taskId) setTaskProgress({ kind: "preflight", progress });
      });
      const conflictSummary = await runTask(
        "检查输出路径冲突",
        () => checkOutputConflicts({
          task_id: taskId,
          operation: {
            kind: "split_sub2api",
            request: buildSplitRequest(draft.draft, { preparedTaskId: preview?.prepared_task_id ?? null }),
          },
        }),
        "split",
      );
      if (!conflictSummary) return;
      if (conflictSummary.conflicts.length) {
        setOverwriteSummary(conflictSummary);
        return;
      }
      await runSplit(false, conflictSummary.prepared_task_id);
    } catch (error) {
      setErrorMessage(errorMessageOf(error));
    } finally {
      unlisten();
      setTaskProgress(null);
    }
  };

  const cancelSplit = async () => {
    const taskId = visibleTaskProgress?.progress.task_id;
    if (!taskId) return;
    try {
      await cancelTask(taskId);
      setTaskProgress((current) => current
        ? { ...current, progress: { ...current.progress, phase: "cancelling", message: "正在取消任务" } }
        : current);
    } catch (error) {
      setErrorMessage(errorMessageOf(error));
    }
  };

  const confirmOverwrite = async () => {
    const preparedTaskId = overwriteSummary?.prepared_task_id;
    setOverwriteSummary(null);
    await runSplit(true, preparedTaskId);
  };

  return {
    preview,
    summary,
    errorMessage,
    overwriteSummary,
    visibleTaskProgress,
    actions: {
      refreshPreview,
      prepareExecute,
      cancelSplit,
      confirmOverwrite,
      cancelOverwrite: () => setOverwriteSummary(null),
    },
  };
}

function errorMessageOf(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

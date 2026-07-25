import { useEffect, useMemo, useRef, useState } from "react";
import { selectJsonFile } from "../../api/dialog";
import {
  cancelTask,
  checkOutputConflicts,
  listenPreflightProgress,
  listenSplitProgress,
  previewSub2api,
  splitSub2api,
} from "../../api/tauri";
import { MAX_CHUNK_SIZE } from "../../lib/constants";
import { latestActiveTask, taskSnapshotToProgress } from "../../lib/tasks";
import { createSharedSource, detectJsonKindFromContent, detectJsonKindFromPath } from "../../lib/workflow";
import type {
  OutputConflictSummary,
  RunTask,
  SharedSourceSetter,
  SharedSourceState,
  SplitSummary,
  Sub2apiPreviewSummary,
  TaskProgressEvent,
  TaskSnapshot,
} from "../../types";
import {
  buildSplitRequest,
  createSplitTaskId,
  deriveSplitOutputPrefix,
  initialSplitProgress,
  splitSource,
  validateChunkSize,
  type SplitDraft,
  type SplitSourceMode,
} from "./splitModel";

export type ActiveSplitProgress = {
  kind: "split" | "preflight";
  progress: TaskProgressEvent;
};

type UseSplitControllerOptions = {
  busy: boolean;
  runTask: RunTask;
  sharedSource?: SharedSourceState | null;
  backendTasks?: TaskSnapshot[];
  onSharedSourceChange: SharedSourceSetter;
};

export function useSplitController({ busy, runTask, sharedSource, backendTasks, onSharedSourceChange }: UseSplitControllerOptions) {
  const [sourceMode, setSourceMode] = useState<SplitSourceMode>("path");
  const [inputPath, setInputPath] = useState("");
  const [jsonContent, setJsonContent] = useState("");
  const [prefix, setPrefix] = useState("");
  const [chunkSize, setChunkSize] = useState(MAX_CHUNK_SIZE);
  const [preview, setPreview] = useState<Sub2apiPreviewSummary | null>(null);
  const [summary, setSummary] = useState<SplitSummary | null>(null);
  const [errorMessage, setErrorMessage] = useState("");
  const [overwriteSummary, setOverwriteSummary] = useState<OutputConflictSummary | null>(null);
  const [taskProgress, setTaskProgress] = useState<ActiveSplitProgress | null>(null);
  const prefixEditedRef = useRef(false);

  const draft: SplitDraft = { sourceMode, inputPath, jsonContent, prefix, chunkSize };
  const recoveredTask = latestActiveTask(backendTasks, ["split", "preflight"]);
  const visibleTaskProgress = taskProgress ?? (recoveredTask
    ? {
        kind: recoveredTask.kind === "preflight" ? "preflight" as const : "split" as const,
        progress: taskSnapshotToProgress(recoveredTask),
      }
    : null);
  const hasPath = inputPath.trim().length > 0;
  const hasInline = jsonContent.trim().length > 0;
  const sourceReady = sourceMode === "path" ? hasPath : hasInline;
  const detectedKind = sourceMode === "inline" ? detectJsonKindFromContent(jsonContent) : detectJsonKindFromPath(inputPath);
  const validationIssue = useMemo(() => validateChunkSize(chunkSize), [chunkSize]);
  const canExecute = sourceReady && !validationIssue;
  const sourceNotice = useMemo(() => {
    if (sourceMode === "path" && hasInline) return "当前选择“文件来源”，粘贴 JSON 会被忽略。";
    if (sourceMode === "inline" && hasPath) return "当前选择“粘贴 JSON”，文件路径会被忽略。";
    return "";
  }, [hasInline, hasPath, sourceMode]);

  const resetOutcome = () => {
    setPreview(null);
    setSummary(null);
    setErrorMessage("");
  };

  const applyPathSource = (value: string) => {
    setInputPath(value);
    resetOutcome();
    if (!prefixEditedRef.current) setPrefix(deriveSplitOutputPrefix(value));
  };

  useEffect(() => {
    if (!sharedSource?.sourcePath) return;
    applyPathSource(sharedSource.sourcePath);
    setSourceMode("path");
  }, [sharedSource?.updatedAtMs]);

  const pickFile = async () => {
    const selected = await selectJsonFile();
    if (!selected) return;
    applyPathSource(selected);
    setSourceMode("path");
    onSharedSourceChange(createSharedSource({ sourcePath: selected, origin: "split", sourceKind: "file", detectedKind: "sub2api" }));
  };

  const updateInputPath = (value: string) => {
    applyPathSource(value);
    if (value.trim()) {
      onSharedSourceChange(
        createSharedSource({ sourcePath: value, origin: "split", sourceKind: "file", detectedKind: detectJsonKindFromPath(value) }),
      );
    }
  };

  const updateJsonContent = (value: string) => {
    setJsonContent(value);
    resetOutcome();
  };

  const updatePrefix = (value: string) => {
    prefixEditedRef.current = true;
    setPrefix(value);
    setPreview(null);
    setSummary(null);
  };

  const updateChunkSize = (value: number) => {
    setChunkSize(value);
    setPreview(null);
    setSummary(null);
  };

  const changeSourceMode = (value: SplitSourceMode) => {
    setSourceMode(value);
    resetOutcome();
  };

  const refreshPreview = async () => {
    if (!sourceReady || busy) return;
    setErrorMessage("");
    try {
      const result = await runTask(
        "Sub2API 分片预览",
        () =>
          previewSub2api({
            task_id: createSplitTaskId("preview"),
            prepared_task_id: preview?.prepared_task_id ?? null,
            source: splitSource(draft),
            chunk_size: chunkSize,
            output_prefix: prefix.trim() || null,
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
        () =>
          splitSub2api(
            buildSplitRequest(draft, {
              overwriteExisting,
              taskId,
              preparedTaskId: preparedTaskId ?? preview?.prepared_task_id ?? null,
            }),
          ),
        "split",
      );
      if (!result) return;
      setSummary(result);
      const firstOutput = result.part_files[0];
      if (firstOutput) {
        onSharedSourceChange(createSharedSource({ sourcePath: firstOutput, origin: "split", sourceKind: "file", detectedKind: "sub2api" }));
      }
    } catch (error) {
      setErrorMessage(errorMessageOf(error));
    } finally {
      unlisten();
      setTaskProgress(null);
    }
  };

  const prepareExecute = async () => {
    if (!canExecute || busy) return;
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
        () =>
          checkOutputConflicts({
            task_id: taskId,
            operation: {
              kind: "split_sub2api",
              request: buildSplitRequest(draft, { preparedTaskId: preview?.prepared_task_id ?? null }),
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
      setTaskProgress((current) =>
        current ? { ...current, progress: { ...current.progress, phase: "cancelling", message: "正在取消任务" } } : current,
      );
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
    sourceMode,
    inputPath,
    jsonContent,
    prefix,
    chunkSize,
    preview,
    summary,
    errorMessage,
    overwriteSummary,
    visibleTaskProgress,
    sourceReady,
    detectedKind,
    validationIssue,
    canExecute,
    sourceNotice,
    actions: {
      pickFile,
      updateInputPath,
      updateJsonContent,
      updatePrefix,
      updateChunkSize,
      changeSourceMode,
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

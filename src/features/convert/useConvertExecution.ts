import { useEffect, useState } from "react";
import { isTaskCancelledError } from "../../api/errors";
import {
  cancelTask,
  checkOutputConflicts,
  convertToSub2api,
  listenConvertProgress,
  listenPreflightProgress,
  listenReverseProgress,
  sub2apiToCpa,
} from "../../api/tauri";
import { latestActiveTask, taskSnapshotToProgress } from "../../lib/tasks";
import type {
  AppendLog,
  ConvertSummary,
  ForwardOutputMode,
  OutputConflictSummary,
  ReverseOutputMode,
  ReverseSummary,
  RunTask,
  TaskProgressEvent,
  TaskSnapshot,
} from "../../types";
import { convertLogDetail, createConvertTaskId, initialConvertProgress } from "./convertModel";
import type { ConvertDraftController } from "./useConvertDraft";

export type ActiveConvertProgress = {
  kind: "convert" | "reverse" | "preflight";
  progress: TaskProgressEvent;
};

type ExecutionTarget = (
  | { mode: "toSub2api"; outputMode: ForwardOutputMode }
  | { mode: "toCpa"; outputMode: ReverseOutputMode }
) & { preparedTaskId?: string | null };

export type LargeOutputPreflight = {
  target: Extract<ExecutionTarget, { mode: "toSub2api" }>;
  summary: OutputConflictSummary;
};

type UseConvertExecutionOptions = {
  busy: boolean;
  runTask: RunTask;
  appendLog: AppendLog;
  backendTasks?: TaskSnapshot[];
  draft: ConvertDraftController;
  sourcePreview: OutputConflictSummary | null;
};

const MAX_PAGE_JSON_ACCOUNTS = 1000;
const LARGE_SINGLE_FILE_THRESHOLD = 300;

export function useConvertExecution({
  busy,
  runTask,
  appendLog,
  backendTasks,
  draft,
  sourcePreview,
}: UseConvertExecutionOptions) {
  const [taskProgress, setTaskProgress] = useState<ActiveConvertProgress | null>(null);
  const [result, setResult] = useState<ConvertSummary | ReverseSummary | null>(null);
  const [errorMessage, setErrorMessage] = useState("");
  const [overwriteSummary, setOverwriteSummary] = useState<OutputConflictSummary | null>(null);
  const [pendingOverwriteTarget, setPendingOverwriteTarget] = useState<ExecutionTarget | null>(null);
  const [largeOutputPreflight, setLargeOutputPreflight] = useState<LargeOutputPreflight | null>(null);

  const recoveredTask = latestActiveTask(
    backendTasks?.filter((task) => !task.task_id.startsWith("source-preview-")),
    ["convert", "reverse", "preflight"],
  );
  const visibleTaskProgress = taskProgress ?? (recoveredTask
    ? {
        kind: recoveredTask.kind === "reverse" ? "reverse" as const : recoveredTask.kind === "preflight" ? "preflight" as const : "convert" as const,
        progress: taskSnapshotToProgress(recoveredTask),
      }
    : null);

  useEffect(() => {
    setResult(null);
    setErrorMessage("");
    setOverwriteSummary(null);
    setPendingOverwriteTarget(null);
    setLargeOutputPreflight(null);
  }, [draft.revision]);

  const runConvertTarget = async (target: ExecutionTarget, overwriteExisting = false) => {
    setErrorMessage("");
    try {
      if (target.mode === "toSub2api") {
        const taskId = createConvertTaskId("convert");
        setTaskProgress({ kind: "convert", progress: initialConvertProgress(taskId, "正在准备账号合并") });
        let unlisten = () => {};
        try {
          unlisten = await listenConvertProgress((progress) => {
            if (progress.task_id === taskId) setTaskProgress({ kind: "convert", progress });
          });
          const summary = await runTask(
            "CPA/Token → Sub2API",
            () => convertToSub2api(draft.buildConvertRequest(target.outputMode, overwriteExisting, taskId, target.preparedTaskId)),
            "convert",
          );
          if (summary) {
            setResult(summary);
            appendLog("转换摘要已生成", "success", convertLogDetail(summary), "convert");
          }
        } finally {
          unlisten();
          setTaskProgress(null);
        }
        return;
      }

      const taskId = createConvertTaskId("reverse");
      setTaskProgress({ kind: "reverse", progress: initialConvertProgress(taskId, "准备反导出 CPA/Token") });
      let unlisten = () => {};
      try {
        unlisten = await listenReverseProgress((progress) => {
          if (progress.task_id === taskId) setTaskProgress({ kind: "reverse", progress });
        });
        const summary = await runTask(
          "Sub2API → CPA/Token",
          () => sub2apiToCpa(draft.buildReverseRequest(target.outputMode, overwriteExisting, taskId, target.preparedTaskId)),
          "convert",
        );
        if (summary) {
          setResult(summary);
          appendLog("反导出已生成单账号 token JSON，refresh/access/id token 会被保留。", "info", convertLogDetail(summary), "convert");
        }
      } finally {
        unlisten();
        setTaskProgress(null);
      }
    } catch (error) {
      setErrorMessage(isTaskCancelledError(error) ? "" : errorMessageOf(error));
    }
  };

  const cancelConvertTask = async () => {
    const taskId = visibleTaskProgress?.progress.task_id;
    if (!taskId) return;
    try {
      await cancelTask(taskId);
      setTaskProgress((current) =>
        current ? { ...current, progress: { ...current.progress, phase: "cancelling", message: "正在取消任务" } } : current,
      );
      appendLog("已发送转换任务取消请求", "warning", { task_id: taskId }, "convert");
    } catch (error) {
      appendLog("取消转换任务失败", "error", { task_id: taskId, error: errorMessageOf(error) }, "convert");
    }
  };

  const continueAfterPreflight = async (target: ExecutionTarget, summary: OutputConflictSummary) => {
    const preparedTarget = { ...target, preparedTaskId: summary.prepared_task_id ?? target.preparedTaskId } as ExecutionTarget;
    if (summary.conflicts.length > 0) {
      setPendingOverwriteTarget(preparedTarget);
      setOverwriteSummary(summary);
      return;
    }
    await runConvertTarget(preparedTarget, false);
  };

  const preflightExecution = async (target: ExecutionTarget, skipLargeConfirm = false) => {
    const taskId = createConvertTaskId("convert-preflight");
    const preparedTaskId = target.preparedTaskId ?? sourcePreview?.prepared_task_id ?? null;
    setTaskProgress({ kind: "preflight", progress: initialConvertProgress(taskId, "正在解析来源并检查输出路径") });
    let unlisten = () => {};
    try {
      unlisten = await listenPreflightProgress((progress) => {
        if (progress.task_id === taskId) setTaskProgress({ kind: "preflight", progress });
      });
      const summary = await runTask(
        "检查输出路径冲突",
        () =>
          checkOutputConflicts(
            target.mode === "toSub2api"
              ? {
                  task_id: taskId,
                  operation: {
                    kind: "convert_to_sub2api",
                    request: draft.buildConvertRequest(target.outputMode, false, undefined, preparedTaskId),
                  },
                }
              : {
                  task_id: taskId,
                  operation: {
                    kind: "sub2api_to_cpa",
                    request: draft.buildReverseRequest(target.outputMode, false, undefined, preparedTaskId),
                  },
                },
          ),
        "convert",
      );
      if (!summary) return;
      const accounts = summary.accounts ?? 0;
      if (target.outputMode === "text" && accounts > MAX_PAGE_JSON_ACCOUNTS) {
        const message = `检测到 ${accounts} 个账号，页面 JSON 最多支持 ${MAX_PAGE_JSON_ACCOUNTS} 个，请改用文件输出。`;
        setErrorMessage(message);
        appendLog(message, "warning", { accounts, output_mode: target.outputMode }, "convert");
        return;
      }
      if (target.mode === "toSub2api" && target.outputMode === "single_file" && accounts > LARGE_SINGLE_FILE_THRESHOLD && !skipLargeConfirm) {
        setLargeOutputPreflight({ target: { ...target, preparedTaskId }, summary });
        return;
      }
      await continueAfterPreflight({ ...target, preparedTaskId }, summary);
    } catch (error) {
      setErrorMessage(errorMessageOf(error));
    } finally {
      unlisten();
      setTaskProgress(null);
    }
  };

  const prepareExecute = async () => {
    if (busy) return;
    const { forwardMode, reverseMode, reverseBatchSize } = draft.outputPreferences;
    if (!draft.sourceReady) {
      appendLog(draft.activeSourceIssue || "转换来源为空，请先选择文件或粘贴 JSON。", "warning", { mode: draft.mode, sourceMode: draft.sourceMode }, "convert");
      return;
    }
    if (draft.outputIssue) {
      appendLog(draft.outputIssue, "warning", { mode: draft.mode, forward_mode: forwardMode, reverse_mode: reverseMode }, "convert");
      return;
    }
    setErrorMessage("");
    if (draft.mode === "toCpa" && draft.reverseBatchIssue) {
      appendLog(draft.reverseBatchIssue, "warning", { batch_size: reverseBatchSize }, "convert");
      return;
    }
    const preparedTaskId = sourcePreview?.prepared_task_id ?? null;
    const target: ExecutionTarget = draft.mode === "toSub2api"
      ? { mode: draft.mode, outputMode: forwardMode, preparedTaskId }
      : { mode: draft.mode, outputMode: reverseMode, preparedTaskId };
    await preflightExecution(target);
  };

  const confirmOverwrite = async () => {
    const target = pendingOverwriteTarget;
    setOverwriteSummary(null);
    setPendingOverwriteTarget(null);
    if (target) await runConvertTarget(target, true);
  };

  const continueLargeSingleFile = async () => {
    const pending = largeOutputPreflight;
    setLargeOutputPreflight(null);
    if (pending) await continueAfterPreflight(pending.target, pending.summary);
  };

  const switchLargeOutputToChunks = async () => {
    const preparedTaskId = largeOutputPreflight?.summary.prepared_task_id ?? sourcePreview?.prepared_task_id ?? null;
    setLargeOutputPreflight(null);
    draft.actions.updateOutputPreferences({ forwardMode: "chunked_files" });
    await preflightExecution({ mode: "toSub2api", outputMode: "chunked_files", preparedTaskId }, true);
  };

  return {
    result,
    errorMessage,
    overwriteSummary,
    largeOutputPreflight,
    visibleTaskProgress,
    actions: {
      prepareExecute,
      cancelConvertTask,
      confirmOverwrite,
      cancelOverwrite: () => {
        setOverwriteSummary(null);
        setPendingOverwriteTarget(null);
      },
      cancelLargeOutput: () => setLargeOutputPreflight(null),
      continueLargeSingleFile,
      switchLargeOutputToChunks,
    },
  };
}

function errorMessageOf(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

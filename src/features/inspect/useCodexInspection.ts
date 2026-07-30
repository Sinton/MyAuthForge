import { useCallback, type Dispatch, type MutableRefObject } from "react";
import { isTaskCancelledError } from "../../api/errors";
import { cancelTask, getInspectResultPage, inspectCodexAccounts, listenInspectProgress } from "../../api/tauri";
import { buildInspectionMetrics } from "../../lib/inspectRules";
import type { AppendLog, InspectSummary, RunTask } from "../../types";
import { appendAnomalyLogs, errorToInspectLogDetail, inspectionLogDetail } from "./inspectLogging";
import {
  INSPECT_CACHE_BATCH_SIZE,
  createInspectTaskId,
  createProgressHandler,
  initialInspectProgress,
} from "./inspectProgress";
import type { InspectAction, InspectState } from "./inspectState";

type CodexInspectionOptions = {
  state: InspectState;
  dispatch: Dispatch<InspectAction>;
  runTask: RunTask;
  appendLog: AppendLog;
  currentTaskIdRef: MutableRefObject<string>;
  resetRecoveredTask: () => void;
  markCompletedTaskHandled: (taskId: string) => void;
};

export function useCodexInspection({
  state,
  dispatch,
  runTask,
  appendLog,
  currentTaskIdRef,
  resetRecoveredTask,
  markCompletedTaskHandled,
}: CodexInspectionOptions) {
  const inspectAccounts = useCallback(async () => {
    const taskId = createInspectTaskId("inspect");
    currentTaskIdRef.current = taskId;
    resetRecoveredTask();
    dispatch({ type: "inspectStarted", progress: initialInspectProgress(taskId) });
    const progressHandler = createProgressHandler(taskId, "inspect", (progress) =>
      dispatch({ type: "progressUpdated", progress }),
    );
    let unlistenProgress: () => void = () => {};
    let summary: InspectSummary | undefined;
    try {
      unlistenProgress = await listenInspectProgress((event) => {
        if (event.task_id !== currentTaskIdRef.current) return;
        progressHandler.push(event);
      });
      summary = await runTask(
        "Codex 账号巡检（本机）",
        () =>
          inspectCodexAccounts({
            input_paths: [state.inputPath],
            json_contents: [],
            recursive: state.recursive,
            proxy: state.proxy.trim() || null,
            timeout_secs: 15,
            concurrency: state.concurrency,
            threshold_percent: state.threshold,
            task_id: taskId,
            batch_size: INSPECT_CACHE_BATCH_SIZE,
            stream_results_only: true,
            emit_result_batches: false,
          }),
        "inspect",
      );
    } catch (error) {
      dispatch({ type: "inspectFailed" });
      if (!isTaskCancelledError(error)) {
        appendLog("巡检任务未完成", "error", errorToInspectLogDetail(error, { task_id: taskId }), "inspect");
      }
    } finally {
      progressHandler.dispose();
      unlistenProgress();
      if (currentTaskIdRef.current === taskId) currentTaskIdRef.current = "";
    }

    if (!summary) {
      dispatch({ type: "inspectFailed" });
      return;
    }
    const completedSummary = { ...summary, results: [] };
    markCompletedTaskHandled(taskId);
    dispatch({
      type: "restoreAvailable",
      taskId,
      summary: completedSummary,
      lastRun: new Date().toLocaleTimeString(),
      readOnly: false,
    });
    appendLog(
      `巡检结果汇总：${completedSummary.total} 个账号，需处理 ${buildInspectionMetrics(completedSummary).needsAction} 个。`,
      "success",
      inspectionLogDetail(completedSummary),
      "inspect",
    );
    try {
      const anomalyPage = await getInspectResultPage({
        task_id: taskId,
        page: 1,
        page_size: 50,
        process_filter: "needs",
        action_filter: "all",
      });
      appendAnomalyLogs({ ...completedSummary, results: anomalyPage.results }, appendLog, anomalyPage.total);
    } catch (error) {
      appendLog(
        "异常账号日志摘要读取失败，巡检结果分页不受影响。",
        "warning",
        errorToInspectLogDetail(error, { task_id: taskId }),
        "inspect",
      );
    }
  }, [
    appendLog,
    currentTaskIdRef,
    dispatch,
    markCompletedTaskHandled,
    resetRecoveredTask,
    runTask,
    state.concurrency,
    state.inputPath,
    state.proxy,
    state.recursive,
    state.threshold,
  ]);

  const cancelCurrentTask = useCallback(async () => {
    const taskId = currentTaskIdRef.current;
    if (!taskId) return;
    try {
      await cancelTask(taskId);
      if (state.progress) {
        dispatch({
          type: "progressUpdated",
          progress: { ...state.progress, phase: "cancelling", message: "正在取消任务" },
        });
      }
      appendLog("已发送取消任务请求", "warning", { task_id: taskId }, "inspect");
    } catch (error) {
      appendLog("取消任务失败", "error", errorToInspectLogDetail(error, { task_id: taskId }), "inspect");
    }
  }, [appendLog, currentTaskIdRef, dispatch, state.progress]);

  return { inspectAccounts, cancelCurrentTask };
}

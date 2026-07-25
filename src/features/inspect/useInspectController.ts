import { useEffect, useMemo, useReducer, useRef } from "react";
import { selectDirectory, selectJsonFile } from "../../api/dialog";
import { isTaskCancelledError } from "../../api/errors";
import {
  cancelTask,
  getInspectResultPage,
  inspectCodexAccounts,
  listenAuthRegistryProgress,
  listenInspectProgress,
  listenInspectResultBatch,
  loadAuthDirectory,
  moveAuthFilesToTrash,
} from "../../api/tauri";
import { buildInspectionMetrics } from "../../lib/inspectRules";
import { trashDirForInput } from "../../lib/path";
import { latestActiveTask, latestCompletedTask, taskSnapshotToProgress } from "../../lib/tasks";
import type {
  AppendLog,
  ActionFilter,
  InspectResult,
  InspectSummary,
  ProcessFilter,
  RunTask,
  SharedSourceState,
  TaskSnapshot,
} from "../../types";
import {
  appendAnomalyLogs,
  authRegistryLogDetail,
  countAnomalies,
  countReadyForInspection,
  errorToInspectLogDetail,
  inspectionLogDetail,
  isInspectAnomaly,
} from "./inspectLogging";
import { persistInspectProxy, readStoredInspectProxy } from "./inspectPreferences";
import {
  AUTH_REGISTRY_BATCH_SIZE,
  INSPECT_RESULT_BATCH_SIZE,
  batchToProgress,
  createInspectTaskId,
  createProgressHandler,
  initialInspectProgress,
} from "./inspectProgress";
import {
  buildActionOptions,
  buildProcessOptions,
  filterInspectionResults,
  inspectionRunStateText,
  sortInspectionResults,
} from "./inspectSelectors";
import { formatTaskTime, inspectSummaryFromTask } from "./inspectRecovery";
import { authSourceKind, createInitialInspectState, inspectReducer } from "./inspectState";

type UseInspectControllerOptions = {
  runTask: RunTask;
  busy: boolean;
  appendLog: AppendLog;
  sharedSource?: SharedSourceState | null;
  backendTasks?: TaskSnapshot[];
};

export function useInspectController({ runTask, busy, appendLog, sharedSource, backendTasks }: UseInspectControllerOptions) {
  const [state, dispatch] = useReducer(inspectReducer, readStoredInspectProxy(), createInitialInspectState);
  const currentTaskIdRef = useRef("");
  const inspectAnomalyResultsRef = useRef<InspectResult[]>([]);
  const appliedSharedSourceRef = useRef(0);
  const recoveredTaskIdRef = useRef("");
  const handledCompletedTaskRef = useRef("");
  const recoveryRequestRef = useRef(0);
  const sourceKind = authSourceKind(state.inputPath);

  useEffect(() => {
    if (!sharedSource?.sourcePath || appliedSharedSourceRef.current === sharedSource.updatedAtMs) return;
    appliedSharedSourceRef.current = sharedSource.updatedAtMs;
    dispatch({ type: "setInputPath", value: sharedSource.sourcePath });
  }, [sharedSource]);

  useEffect(() => {
    if (currentTaskIdRef.current && !recoveredTaskIdRef.current) return;
    const task = latestActiveTask(backendTasks, ["auth_registry", "inspect"]);
    if (task) {
      currentTaskIdRef.current = task.task_id;
      recoveredTaskIdRef.current = task.task_id;
      const progress = {
        ...taskSnapshotToProgress(task),
        kind: task.kind === "auth_registry" ? ("auth-registry" as const) : ("inspect" as const),
      };
      if (task.kind === "auth_registry") dispatch({ type: "loadStarted" });
      else dispatch({ type: "inspectStarted", progress });
      dispatch({ type: "progressUpdated", progress });
      return;
    }

    const recoveredTaskId = recoveredTaskIdRef.current;
    const terminal = recoveredTaskId ? backendTasks?.find((item) => item.task_id === recoveredTaskId) : null;
    if (terminal && terminal.status !== "running" && terminal.status !== "cancelling") {
      currentTaskIdRef.current = "";
      recoveredTaskIdRef.current = "";
      handledCompletedTaskRef.current = terminal.task_id;
      if (terminal.status === "completed" && terminal.kind === "inspect") {
        dispatch({
          type: "restoreAvailable",
          taskId: terminal.task_id,
          summary: inspectSummaryFromTask(terminal),
          lastRun: formatTaskTime(terminal.updated_at),
          readOnly: true,
        });
        appendLog("后台巡检已完成，正在恢复分页结果。", "success", terminal.outcome?.summary, "inspect");
        return;
      }
      if (terminal.kind === "auth_registry") dispatch({ type: "loadFailed" });
      else dispatch({ type: "inspectFailed" });
      appendLog(terminal.message, terminal.status === "failed" ? "error" : "warning", terminal, "inspect");
      return;
    }

    const completed = latestCompletedTask(backendTasks, ["inspect"]);
    if (!completed || handledCompletedTaskRef.current === completed.task_id) return;
    handledCompletedTaskRef.current = completed.task_id;
    dispatch({
      type: "restoreAvailable",
      taskId: completed.task_id,
      summary: inspectSummaryFromTask(completed),
      lastRun: formatTaskTime(completed.updated_at),
      readOnly: true,
    });
    appendLog("已发现可恢复的巡检任务，正在按页读取结果。", "info", completed.outcome?.summary, "inspect");
  }, [backendTasks]);

  useEffect(() => {
    if (!state.resultCacheTaskId) return;
    const requestId = ++recoveryRequestRef.current;
    dispatch({ type: "restorePageStarted" });
    void getInspectResultPage({
      task_id: state.resultCacheTaskId,
      page: state.page,
      page_size: state.pageSize,
      process_filter: state.processFilter,
      action_filter: state.actionFilter,
    })
      .then((page) => {
        if (requestId === recoveryRequestRef.current) dispatch({ type: "restorePageSucceeded", page });
      })
      .catch((error) => {
        if (requestId !== recoveryRequestRef.current) return;
        const message = error instanceof Error ? error.message : String(error);
        dispatch({ type: "restorePageFailed", message });
        appendLog("恢复巡检分页结果失败", "error", { task_id: state.resultCacheTaskId, error: message }, "inspect");
      });
  }, [
    state.actionFilter,
    state.page,
    state.pageSize,
    state.processFilter,
    state.resultCacheTaskId,
    state.resultRecoveryRevision,
  ]);

  const loadAuthSource = async (path = state.inputPath) => {
    if (!path.trim()) return;
    const kind = authSourceKind(path);
    const recursive = kind === "directory" && state.recursive;
    const sourceLabel = kind === "file" ? "认证文件" : "认证文件夹";
    const taskId = createInspectTaskId("auth");
    currentTaskIdRef.current = taskId;
    recoveredTaskIdRef.current = "";
    dispatch({ type: "loadStarted" });
    appendLog(`加载${sourceLabel}：${path}`, "info", { path, recursive, source_kind: kind }, "inspect");
    const progressHandler = createProgressHandler(taskId, "auth-registry", (progress) => dispatch({ type: "progressUpdated", progress }));
    const unlisten = await listenAuthRegistryProgress((event) => {
      if (event.task_id !== currentTaskIdRef.current) return;
      progressHandler.push(event);
    });
    try {
      const summary = await loadAuthDirectory({ input_path: path, recursive, task_id: taskId, batch_size: AUTH_REGISTRY_BATCH_SIZE });
      dispatch({ type: "loadSucceeded", summary, lastRun: new Date().toLocaleTimeString() });
      appendLog(`已加载本地 Auth Registry：${summary.total} 个；可巡检 ${countReadyForInspection(summary)} 个。`, "success", authRegistryLogDetail(summary), "inspect");
    } catch (error) {
      dispatch({ type: "loadFailed" });
      const cancelled = isTaskCancelledError(error);
      appendLog(
        cancelled ? "认证来源加载已取消" : `加载失败：${error instanceof Error ? error.message : String(error)}`,
        cancelled ? "warning" : "error",
        errorToInspectLogDetail(error, { path }),
        "inspect",
      );
    } finally {
      progressHandler.dispose();
      unlisten();
      if (currentTaskIdRef.current === taskId) currentTaskIdRef.current = "";
    }
  };

  const pickAuthSourceDirectory = async () => {
    const selected = await selectDirectory();
    if (!selected) return;
    dispatch({ type: "setInputPath", value: selected });
    await loadAuthSource(selected);
  };

  const pickJsonFile = async () => {
    const selected = await selectJsonFile();
    if (!selected) return;
    dispatch({ type: "setInputPath", value: selected });
    await loadAuthSource(selected);
  };

  const inspectAccounts = async () => {
    const taskId = createInspectTaskId("inspect");
    currentTaskIdRef.current = taskId;
    recoveredTaskIdRef.current = "";
    inspectAnomalyResultsRef.current = [];
    dispatch({ type: "inspectStarted", progress: initialInspectProgress(taskId) });
    const progressHandler = createProgressHandler(taskId, "inspect", (progress) => dispatch({ type: "progressUpdated", progress }));
    const unlistenProgress = await listenInspectProgress((event) => {
      if (event.task_id !== currentTaskIdRef.current) return;
      progressHandler.push(event);
    });
    const unlistenBatch = await listenInspectResultBatch((event) => {
      if (event.task_id !== currentTaskIdRef.current) return;
      if (inspectAnomalyResultsRef.current.length < 50) {
        const remaining = 50 - inspectAnomalyResultsRef.current.length;
        inspectAnomalyResultsRef.current.push(...event.results.filter(isInspectAnomaly).slice(0, remaining));
      }
      progressHandler.push(batchToProgress(event));
    });
    let summary: InspectSummary | undefined;
    try {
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
            batch_size: INSPECT_RESULT_BATCH_SIZE,
            stream_results_only: true,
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
      unlistenBatch();
      if (currentTaskIdRef.current === taskId) currentTaskIdRef.current = "";
    }
    if (summary) {
      const completedSummary = { ...summary, results: [] };
      handledCompletedTaskRef.current = taskId;
      dispatch({
        type: "restoreAvailable",
        taskId,
        summary: completedSummary,
        lastRun: new Date().toLocaleTimeString(),
        readOnly: false,
      });
      appendLog(`巡检结果汇总：${completedSummary.total} 个账号，需处理 ${buildInspectionMetrics(completedSummary).needsAction} 个。`, "success", inspectionLogDetail(completedSummary), "inspect");
      appendAnomalyLogs(
        { ...completedSummary, results: inspectAnomalyResultsRef.current },
        appendLog,
        countAnomalies(completedSummary),
      );
    } else {
      dispatch({ type: "inspectFailed" });
    }
  };

  const cancelCurrentTask = async () => {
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
  };

  const moveItemsToTrash = async (items: InspectResult[], label: string) => {
    const paths = Array.from(new Set(items.map((item) => item.path).filter((path) => path.toLowerCase().endsWith(".json"))));
    if (paths.length === 0) {
      appendLog(`${label}：没有可移动的认证 JSON 文件。`, "warning", { requested: items.length }, "inspect");
      return;
    }

    dispatch({ type: "moveStarted" });
    try {
      const result = await moveAuthFilesToTrash({
        paths,
        trash_dir: trashDirForInput(state.inputPath),
      });
      appendLog(`${label}：已移动 ${result.moved} 个到废纸箱；跳过 ${result.skipped} 个。`, "success", result, "inspect");
      await loadAuthSource();
    } catch (error) {
      appendLog(`${label}失败：${error instanceof Error ? error.message : String(error)}`, "error", errorToInspectLogDetail(error, { paths }), "inspect");
    } finally {
      dispatch({ type: "moveFinished" });
    }
  };

  const metrics = useMemo(() => buildInspectionMetrics(state.summary), [state.summary]);

  const serverPaged = Boolean(state.resultCacheTaskId);
  const sorted = useMemo(
    () => serverPaged ? state.summary?.results ?? [] : sortInspectionResults(state.summary, state.phase),
    [serverPaged, state.phase, state.summary],
  );
  const filtered = useMemo(
    () => serverPaged ? sorted : filterInspectionResults(sorted, state.processFilter, state.actionFilter),
    [serverPaged, sorted, state.actionFilter, state.processFilter],
  );
  const filteredTotal = serverPaged ? state.resultFilteredTotal : filtered.length;
  const totalPages = serverPaged ? state.resultTotalPages : Math.max(1, Math.ceil(filtered.length / state.pageSize));
  const currentPage = Math.min(state.page, totalPages);
  const paged = useMemo(
    () => serverPaged ? filtered : filtered.slice((currentPage - 1) * state.pageSize, currentPage * state.pageSize),
    [serverPaged, filtered, currentPage, state.pageSize],
  );

  const processOptions = buildProcessOptions(state.summary?.total ?? 0, metrics);
  const actionOptions = buildActionOptions(state.summary?.total ?? 0, metrics);
  const runStateText = inspectionRunStateText({ loadingDirectory: state.loadingDirectory, phase: state.phase, busy });

  return {
    state,
    metrics,
    sorted,
    filtered,
    paged,
    filteredTotal,
    totalPages,
    currentPage,
    sourceKind,
    processOptions,
    actionOptions,
    runStateText,
    serverPaged,
    loadAuthSource,
    loadDirectory: loadAuthSource,
    pickAuthSourceDirectory,
    pickDirectory: pickAuthSourceDirectory,
    pickJsonFile,
    inspectAccounts,
    cancelCurrentTask,
    moveItemsToTrash,
    setInputPath: (value: string) => dispatch({ type: "setInputPath", value }),
    setRecursive: (value: boolean) => dispatch({ type: "setRecursive", value }),
    setProxy: (value: string) => {
      persistInspectProxy(value);
      dispatch({ type: "setProxy", value });
    },
    setConcurrency: (value: number) => dispatch({ type: "setConcurrency", value }),
    setThreshold: (value: number) => dispatch({ type: "setThreshold", value }),
    toggleConfig: () => dispatch({ type: "toggleConfig" }),
    setProcessFilter: (value: ProcessFilter) => dispatch({ type: "setProcessFilter", value }),
    setActionFilter: (value: ActionFilter) => dispatch({ type: "setActionFilter", value }),
    setPage: (value: number) => dispatch({ type: "setPage", value: Math.max(1, Math.min(value, totalPages)) }),
    setPageSize: (value: number) => dispatch({ type: "setPageSize", value }),
    retryResultRecovery: () => dispatch({ type: "retryRestorePage" }),
  };
}

export type InspectController = ReturnType<typeof useInspectController>;

export { authSourceKind } from "./inspectState";

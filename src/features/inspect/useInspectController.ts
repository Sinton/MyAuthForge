import { useEffect, useMemo, useReducer, useRef } from "react";
import { selectDirectory, selectJsonFile } from "../../api/dialog";
import {
  inspectCodexAccounts,
  listenAuthRegistryProgress,
  listenInspectProgress,
  listenInspectResultBatch,
  loadAuthDirectory,
  moveAuthFilesToTrash,
} from "../../api/tauri";
import { DEFAULT_SOURCE } from "../../lib/constants";
import { buildInspectionMetrics, diagnosticReason, recommendationFor } from "../../lib/inspectRules";
import { trashDirForInput } from "../../lib/path";
import type {
  AppendLog,
  ActionFilter,
  InspectPhase,
  InspectResult,
  InspectResultBatchEvent,
  InspectSummary,
  InspectTaskProgress,
  ProcessFilter,
  RunTask,
  SharedSourceState,
  TaskProgressEvent,
} from "../../types";

type InspectState = {
  inputPath: string;
  recursive: boolean;
  proxy: string;
  concurrency: number;
  threshold: number;
  configOpen: boolean;
  processFilter: ProcessFilter;
  actionFilter: ActionFilter;
  page: number;
  pageSize: number;
  summary: InspectSummary | null;
  phase: InspectPhase;
  progress: InspectTaskProgress | null;
  loadingDirectory: boolean;
  movingToTrash: boolean;
  lastRun: string;
};

type InspectAction =
  | { type: "setInputPath"; value: string }
  | { type: "setRecursive"; value: boolean }
  | { type: "setProxy"; value: string }
  | { type: "setConcurrency"; value: number }
  | { type: "setThreshold"; value: number }
  | { type: "toggleConfig" }
  | { type: "setProcessFilter"; value: ProcessFilter }
  | { type: "setActionFilter"; value: ActionFilter }
  | { type: "setPage"; value: number }
  | { type: "setPageSize"; value: number }
  | { type: "loadStarted" }
  | { type: "loadSucceeded"; summary: InspectSummary; lastRun: string }
  | { type: "loadFailed" }
  | { type: "inspectStarted"; progress: InspectTaskProgress }
  | { type: "inspectFailed" }
  | { type: "inspectSucceeded"; summary: InspectSummary; lastRun: string }
  | { type: "progressUpdated"; progress: InspectTaskProgress }
  | { type: "moveStarted" }
  | { type: "moveFinished" };

const INSPECT_PROXY_STORAGE_KEY = "sub2api.inspect.proxy";
const AUTH_REGISTRY_BATCH_SIZE = 50;
const INSPECT_RESULT_BATCH_SIZE = 1;
const PROGRESS_THROTTLE_MS = 150;
const DEFAULT_RESULT_PAGE_SIZE = 50;

function readStoredInspectProxy() {
  if (typeof window === "undefined") return "";
  try {
    return window.localStorage.getItem(INSPECT_PROXY_STORAGE_KEY) ?? "";
  } catch {
    return "";
  }
}

function persistInspectProxy(value: string) {
  if (typeof window === "undefined") return;
  try {
    const proxy = value.trim();
    if (proxy) {
      window.localStorage.setItem(INSPECT_PROXY_STORAGE_KEY, proxy);
    } else {
      window.localStorage.removeItem(INSPECT_PROXY_STORAGE_KEY);
    }
  } catch {
    // Ignore storage failures; the current in-memory value still works.
  }
}

const initialState: InspectState = {
  inputPath: DEFAULT_SOURCE,
  recursive: true,
  proxy: readStoredInspectProxy(),
  concurrency: 8,
  threshold: 100,
  configOpen: false,
  processFilter: "all",
  actionFilter: "all",
  page: 1,
  pageSize: DEFAULT_RESULT_PAGE_SIZE,
  summary: null,
  phase: "idle",
  progress: null,
  loadingDirectory: false,
  movingToTrash: false,
  lastRun: "",
};

function inspectReducer(state: InspectState, action: InspectAction): InspectState {
  switch (action.type) {
    case "setInputPath":
      return { ...state, inputPath: action.value };
    case "setRecursive":
      return { ...state, recursive: action.value };
    case "setProxy":
      return { ...state, proxy: action.value };
    case "setConcurrency":
      return { ...state, concurrency: action.value };
    case "setThreshold":
      return { ...state, threshold: action.value };
    case "toggleConfig":
      return { ...state, configOpen: !state.configOpen };
    case "setProcessFilter":
      return { ...state, processFilter: action.value, page: 1 };
    case "setActionFilter":
      return { ...state, actionFilter: action.value, page: 1 };
    case "setPage":
      return { ...state, page: action.value };
    case "setPageSize":
      return { ...state, pageSize: action.value, page: 1 };
    case "loadStarted":
      return { ...state, loadingDirectory: true, progress: null };
    case "loadSucceeded":
      return {
        ...state,
        summary: action.summary,
        phase: "loaded",
        lastRun: action.lastRun,
        loadingDirectory: false,
        progress: null,
      };
    case "loadFailed":
      return { ...state, phase: "idle", loadingDirectory: false, progress: null };
    case "inspectStarted":
      return { ...state, phase: "inspecting", progress: action.progress };
    case "inspectFailed":
      return { ...state, phase: state.summary ? "loaded" : "idle", progress: null };
    case "inspectSucceeded":
      return { ...state, summary: action.summary, phase: "inspected", lastRun: action.lastRun, progress: null };
    case "progressUpdated": {
      const summary = {
        total: action.progress.total,
        results: state.summary?.results ?? [],
        counts: action.progress.counts,
      };
      return { ...state, progress: action.progress, summary };
    }
    case "moveStarted":
      return { ...state, movingToTrash: true };
    case "moveFinished":
      return { ...state, movingToTrash: false };
    default:
      return state;
  }
}

type UseInspectControllerOptions = {
  runTask: RunTask;
  busy: boolean;
  appendLog: AppendLog;
  sharedSource?: SharedSourceState | null;
};

export function useInspectController({ runTask, busy, appendLog, sharedSource }: UseInspectControllerOptions) {
  const [state, dispatch] = useReducer(inspectReducer, initialState);
  const currentTaskIdRef = useRef("");
  const inspectBatchResultsRef = useRef<InspectResult[]>([]);
  const appliedSharedSourceRef = useRef(0);
  const sourceKind = authSourceKind(state.inputPath);

  useEffect(() => {
    if (!sharedSource?.sourcePath || appliedSharedSourceRef.current === sharedSource.updatedAtMs) return;
    appliedSharedSourceRef.current = sharedSource.updatedAtMs;
    dispatch({ type: "setInputPath", value: sharedSource.sourcePath });
  }, [sharedSource]);

  const loadAuthSource = async (path = state.inputPath) => {
    if (!path.trim()) return;
    const kind = authSourceKind(path);
    const recursive = kind === "directory" && state.recursive;
    const sourceLabel = kind === "file" ? "认证文件" : "认证文件夹";
    const taskId = createTaskId("auth");
    currentTaskIdRef.current = taskId;
    dispatch({ type: "loadStarted" });
    appendLog(`加载${sourceLabel}：${path}`, "info", { path, recursive, source_kind: kind }, "inspect");
    const progressHandler = createProgressHandler(taskId, "auth-registry", (progress) => dispatch({ type: "progressUpdated", progress }));
    const unlisten = await listenAuthRegistryProgress((event) => {
      if (event.task_id !== currentTaskIdRef.current) return;
      progressHandler(event);
    });
    try {
      const summary = await loadAuthDirectory({ input_path: path, recursive, task_id: taskId, batch_size: AUTH_REGISTRY_BATCH_SIZE });
      dispatch({ type: "loadSucceeded", summary, lastRun: new Date().toLocaleTimeString() });
      appendLog(`已加载本地 Auth Registry：${summary.total} 个；可巡检 ${countReadyForInspection(summary)} 个。`, "success", authRegistryLogDetail(summary), "inspect");
    } catch (error) {
      dispatch({ type: "loadFailed" });
      appendLog(`加载失败：${error instanceof Error ? error.message : String(error)}`, "error", errorToLogDetail(error, { path }), "inspect");
    } finally {
      unlisten();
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
    const taskId = createTaskId("inspect");
    currentTaskIdRef.current = taskId;
    inspectBatchResultsRef.current = [];
    dispatch({ type: "inspectStarted", progress: initialInspectProgress(taskId) });
    const progressHandler = createProgressHandler(taskId, "inspect", (progress) => dispatch({ type: "progressUpdated", progress }));
    const unlistenProgress = await listenInspectProgress((event) => {
      if (event.task_id !== currentTaskIdRef.current) return;
      progressHandler(event);
    });
    const unlistenBatch = await listenInspectResultBatch((event) => {
      if (event.task_id !== currentTaskIdRef.current) return;
      inspectBatchResultsRef.current.push(...event.results);
      progressHandler(batchToProgress(event));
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
          }),
        "inspect",
      );
    } finally {
      unlistenProgress();
      unlistenBatch();
    }
    if (summary) {
      inspectBatchResultsRef.current = summary.results;
      dispatch({ type: "inspectSucceeded", summary, lastRun: new Date().toLocaleTimeString() });
      appendLog(`巡检结果汇总：${summary.total} 个账号，需处理 ${buildInspectionMetrics(summary).needsAction} 个。`, "success", inspectionLogDetail(summary), "inspect");
      appendAnomalyLogs(summary, appendLog);
    } else {
      dispatch({ type: "inspectFailed" });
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
      appendLog(`${label}失败：${error instanceof Error ? error.message : String(error)}`, "error", errorToLogDetail(error, { paths }), "inspect");
    } finally {
      dispatch({ type: "moveFinished" });
    }
  };

  const metrics = useMemo(() => buildInspectionMetrics(state.summary), [state.summary]);

  const sorted = useMemo(
    () => {
      if (state.phase !== "inspected") return [];
      return (
        state.summary?.results
          .slice()
          .sort((left, right) => recommendationFor(left).key.localeCompare(recommendationFor(right).key) || left.email.localeCompare(right.email)) ?? []
      );
    },
    [state.phase, state.summary],
  );

  const filtered = useMemo(
    () =>
      sorted.filter((item) => {
        const action = recommendationFor(item).key;
        const needsAction = action !== "keep" && action !== "pending";
        const processOk = state.processFilter === "all" || (state.processFilter === "needs" ? needsAction : !needsAction);
        const actionOk = state.actionFilter === "all" || state.actionFilter === action;
        return processOk && actionOk;
      }),
    [sorted, state.actionFilter, state.processFilter],
  );
  const totalPages = Math.max(1, Math.ceil(filtered.length / state.pageSize));
  const currentPage = Math.min(state.page, totalPages);
  const paged = useMemo(
    () => filtered.slice((currentPage - 1) * state.pageSize, currentPage * state.pageSize),
    [filtered, currentPage, state.pageSize],
  );

  const processOptions = [
    { id: "all" as const, label: "全部", count: state.summary?.total ?? 0 },
    { id: "needs" as const, label: "需处理", count: metrics.needsAction },
    { id: "ok" as const, label: "无需处理", count: metrics.keep },
  ];

  const actionOptions = [
    { id: "all" as const, label: "全部", count: state.summary?.total ?? 0 },
    { id: "pending" as const, label: "待巡检", count: metrics.pending },
    { id: "relogin" as const, label: "重新登录", count: metrics.relogin },
    { id: "delete" as const, label: "仅删除", count: metrics.delete },
    { id: "disable" as const, label: "仅禁用", count: metrics.disable },
    { id: "review" as const, label: "复核", count: metrics.review },
    { id: "enable" as const, label: "仅启用", count: metrics.enable },
    { id: "keep" as const, label: "保留", count: metrics.keep },
  ];

  const runStateText = state.loadingDirectory
    ? "加载中"
    : state.phase === "inspecting"
      ? "巡检中"
    : busy
      ? "运行中"
      : state.phase === "inspected"
        ? "已完成"
        : state.phase === "loaded"
          ? "已加载"
          : "待开始";

  return {
    state,
    metrics,
    sorted,
    filtered,
    paged,
    totalPages,
    currentPage,
    sourceKind,
    processOptions,
    actionOptions,
    runStateText,
    loadAuthSource,
    loadDirectory: loadAuthSource,
    pickAuthSourceDirectory,
    pickDirectory: pickAuthSourceDirectory,
    pickJsonFile,
    inspectAccounts,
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
  };
}

export type InspectController = ReturnType<typeof useInspectController>;

export function authSourceKind(path: string): "file" | "directory" {
  return path.trim().toLowerCase().endsWith(".json") ? "file" : "directory";
}

function authRegistryLogDetail(summary: InspectSummary) {
  return {
    total: summary.total,
    ready: countReadyForInspection(summary),
    disabled: summary.counts.disabled ?? countByStatus(summary, "disabled"),
    invalid: summary.counts.invalid ?? countByStatus(summary, "invalid"),
    duplicate: summary.counts.duplicate ?? countByStatus(summary, "duplicate"),
    expired: summary.counts.expired ?? countByStatus(summary, "expired"),
  };
}

function inspectionLogDetail(summary: InspectSummary) {
  const metrics = buildInspectionMetrics(summary);
  return {
    total: summary.total,
    available: summary.results.filter((item) => item.group === "available").length,
    exhausted: metrics.exhausted,
    relogin: metrics.relogin,
    delete: metrics.delete,
    disable: metrics.disable,
    enable: metrics.enable,
    review: metrics.review,
    keep: metrics.keep,
  };
}

function appendAnomalyLogs(summary: InspectSummary, appendLog: AppendLog) {
  const anomalyItems = summary.results.filter((item) => anomalyLevel(item) !== null).slice(0, 50);
  for (const item of anomalyItems) {
    const level = anomalyLevel(item);
    if (!level) continue;
    const action = recommendationFor(item);
    appendLog(`账号诊断：${item.email || item.name || item.auth_index} · ${action.label}`, level, diagnosticLogDetail(item), "inspect");
  }
  const totalAnomalies = summary.results.filter((item) => anomalyLevel(item) !== null).length;
  if (totalAnomalies > anomalyItems.length) {
    appendLog(`账号诊断已截断：仅显示前 ${anomalyItems.length} 条异常日志。`, "warning", { total_anomalies: totalAnomalies }, "inspect");
  }
}

function anomalyLevel(item: InspectResult) {
  const errorGroups = new Set(["error", "expired", "invalidated", "deactivated"]);
  const warningGroups = new Set(["exhausted", "duplicate", "invalid", "disabled"]);
  if (errorGroups.has(item.group)) return "error" as const;
  if (warningGroups.has(item.group) || warningGroups.has(item.status)) return "warning" as const;
  return null;
}

function diagnosticLogDetail(item: InspectResult) {
  return {
    email: item.email,
    provider: item.provider,
    status: item.status,
    group: item.group,
    status_code: item.status_code,
    error_type: item.error_type,
    error_code: item.error_code,
    diagnostic: diagnosticReason(item),
    path: item.path,
  };
}

function countByStatus(summary: InspectSummary, status: string) {
  return summary.results.filter((item) => item.status === status).length;
}

function countReadyForInspection(summary: InspectSummary) {
  return summary.counts.pending ?? summary.counts.ready ?? countByStatus(summary, "ready");
}

function errorToLogDetail(error: unknown, extra: Record<string, unknown>) {
  return {
    ...extra,
    error: error instanceof Error ? { name: error.name, message: error.message } : String(error),
  };
}

function createTaskId(prefix: string) {
  return `${prefix}-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

function initialInspectProgress(taskId: string): InspectTaskProgress {
  return {
    kind: "inspect",
    task_id: taskId,
    phase: "starting",
    processed: 0,
    total: 0,
    counts: {},
    message: "准备开始本机巡检",
  };
}

function createProgressHandler(taskId: string, kind: InspectTaskProgress["kind"], dispatchProgress: (progress: InspectTaskProgress) => void) {
  let lastEmit = 0;
  let timer: number | undefined;
  let latest: TaskProgressEvent | null = null;

  const flush = () => {
    if (!latest) return;
    lastEmit = Date.now();
    dispatchProgress({ ...latest, kind });
    latest = null;
    timer = undefined;
  };

  return (event: TaskProgressEvent) => {
    if (event.task_id !== taskId) return;
    latest = event;
    const elapsed = Date.now() - lastEmit;
    if (elapsed >= PROGRESS_THROTTLE_MS || event.phase === "completed") {
      if (timer) window.clearTimeout(timer);
      flush();
      return;
    }
    if (!timer) {
      timer = window.setTimeout(flush, PROGRESS_THROTTLE_MS - elapsed);
    }
  };
}

function batchToProgress(event: InspectResultBatchEvent): TaskProgressEvent {
  return {
    task_id: event.task_id,
    phase: "inspecting",
    processed: event.processed,
    total: event.total,
    counts: event.counts,
    message: event.message,
  };
}

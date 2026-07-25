import type {
  ActionFilter,
  InspectPhase,
  InspectResultPage,
  InspectSummary,
  InspectTaskProgress,
  ProcessFilter,
} from "../../types";

export const DEFAULT_RESULT_PAGE_SIZE = 50;

export type InspectState = {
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
  resultCacheTaskId: string;
  resultFilteredTotal: number;
  resultTotalPages: number;
  recoveringResults: boolean;
  resultRecoveryError: string;
  resultReadOnly: boolean;
  resultRecoveryRevision: number;
};

export type InspectAction =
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
  | { type: "restoreAvailable"; taskId: string; summary: InspectSummary; lastRun: string; readOnly: boolean }
  | { type: "restorePageStarted" }
  | { type: "restorePageSucceeded"; page: InspectResultPage }
  | { type: "restorePageFailed"; message: string }
  | { type: "retryRestorePage" }
  | { type: "progressUpdated"; progress: InspectTaskProgress }
  | { type: "moveStarted" }
  | { type: "moveFinished" };

export function createInitialInspectState(proxy: string): InspectState {
  return {
    inputPath: "",
    recursive: true,
    proxy,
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
    resultCacheTaskId: "",
    resultFilteredTotal: 0,
    resultTotalPages: 1,
    recoveringResults: false,
    resultRecoveryError: "",
    resultReadOnly: false,
    resultRecoveryRevision: 0,
  };
}

export function inspectReducer(state: InspectState, action: InspectAction): InspectState {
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
      return {
        ...state,
        summary: null,
        phase: "idle",
        page: 1,
        loadingDirectory: true,
        progress: null,
        resultCacheTaskId: "",
        recoveringResults: false,
        resultRecoveryError: "",
        resultReadOnly: false,
      };
    case "loadSucceeded":
      return {
        ...state,
        summary: action.summary,
        phase: "loaded",
        lastRun: action.lastRun,
        loadingDirectory: false,
        progress: null,
        resultCacheTaskId: "",
        resultFilteredTotal: 0,
        resultTotalPages: 1,
        recoveringResults: false,
        resultRecoveryError: "",
        resultReadOnly: false,
      };
    case "loadFailed":
      return { ...state, phase: "idle", loadingDirectory: false, progress: null };
    case "inspectStarted":
      return {
        ...state,
        phase: "inspecting",
        page: 1,
        progress: action.progress,
        resultCacheTaskId: "",
        resultFilteredTotal: 0,
        resultTotalPages: 1,
        recoveringResults: false,
        resultRecoveryError: "",
        resultReadOnly: false,
      };
    case "inspectFailed":
      return { ...state, phase: state.summary ? "loaded" : "idle", progress: null };
    case "inspectSucceeded":
      return {
        ...state,
        summary: action.summary,
        phase: "inspected",
        lastRun: action.lastRun,
        progress: null,
        resultCacheTaskId: "",
        resultFilteredTotal: action.summary.total,
        resultTotalPages: Math.max(1, Math.ceil(action.summary.total / state.pageSize)),
        recoveringResults: false,
        resultRecoveryError: "",
        resultReadOnly: false,
      };
    case "restoreAvailable":
      return {
        ...state,
        summary: action.summary,
        phase: "inspected",
        lastRun: action.lastRun,
        progress: null,
        page: 1,
        resultCacheTaskId: action.taskId,
        resultFilteredTotal: action.summary.total,
        resultTotalPages: Math.max(1, Math.ceil(action.summary.total / state.pageSize)),
        recoveringResults: true,
        resultRecoveryError: "",
        resultReadOnly: action.readOnly,
      };
    case "restorePageStarted":
      return { ...state, recoveringResults: true, resultRecoveryError: "" };
    case "restorePageSucceeded":
      return {
        ...state,
        summary: {
          total: action.page.unfiltered_total,
          counts: action.page.counts,
          results: action.page.results,
        },
        page: action.page.page,
        pageSize: action.page.page_size,
        resultFilteredTotal: action.page.total,
        resultTotalPages: action.page.total_pages,
        recoveringResults: false,
        resultRecoveryError: "",
      };
    case "restorePageFailed":
      return {
        ...state,
        recoveringResults: false,
        resultRecoveryError: action.message,
      };
    case "retryRestorePage":
      return {
        ...state,
        resultRecoveryError: "",
        resultRecoveryRevision: state.resultRecoveryRevision + 1,
      };
    case "progressUpdated":
      return {
        ...state,
        progress: action.progress,
        summary: {
          total: action.progress.total,
          results: state.summary?.results ?? [],
          counts: action.progress.counts,
        },
      };
    case "moveStarted":
      return { ...state, movingToTrash: true };
    case "moveFinished":
      return { ...state, movingToTrash: false };
    default:
      return state;
  }
}

export function authSourceKind(path: string): "file" | "directory" {
  return path.trim().toLowerCase().endsWith(".json") ? "file" : "directory";
}

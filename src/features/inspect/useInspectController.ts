import { useEffect, useMemo, useReducer, useRef } from "react";
import { buildInspectionMetrics } from "../../lib/inspectRules";
import type {
  ActionFilter,
  AppendLog,
  ProcessFilter,
  RunTask,
  SharedSourceState,
  TaskSnapshot,
} from "../../types";
import { persistInspectProxy, readStoredInspectProxy } from "./inspectPreferences";
import {
  buildActionOptions,
  buildProcessOptions,
  filterInspectionResults,
  inspectionRunStateText,
  sortInspectionResults,
} from "./inspectSelectors";
import { authSourceKind, createInitialInspectState, inspectReducer } from "./inspectState";
import { useAuthSourceLoader } from "./useAuthSourceLoader";
import { useCodexInspection } from "./useCodexInspection";
import { useInspectResultRecovery } from "./useInspectResultRecovery";
import { useInspectTaskRecovery } from "./useInspectTaskRecovery";
import { useInspectTrashActions } from "./useInspectTrashActions";

type UseInspectControllerOptions = {
  runTask: RunTask;
  busy: boolean;
  appendLog: AppendLog;
  sharedSource?: SharedSourceState | null;
  backendTasks?: TaskSnapshot[];
};

export function useInspectController({
  runTask,
  busy,
  appendLog,
  sharedSource,
  backendTasks,
}: UseInspectControllerOptions) {
  const [state, dispatch] = useReducer(inspectReducer, readStoredInspectProxy(), createInitialInspectState);
  const currentTaskIdRef = useRef("");
  const appliedSharedSourceRef = useRef(0);
  const sourceKind = authSourceKind(state.inputPath);

  useEffect(() => {
    if (!sharedSource?.sourcePath || appliedSharedSourceRef.current === sharedSource.updatedAtMs) return;
    appliedSharedSourceRef.current = sharedSource.updatedAtMs;
    dispatch({ type: "setInputPath", value: sharedSource.sourcePath });
  }, [sharedSource]);

  const taskRecovery = useInspectTaskRecovery({
    backendTasks,
    currentTaskIdRef,
    dispatch,
    appendLog,
  });
  useInspectResultRecovery({ state, dispatch, appendLog });

  const sourceLoader = useAuthSourceLoader({
    state,
    dispatch,
    appendLog,
    currentTaskIdRef,
    resetRecoveredTask: taskRecovery.resetRecoveredTask,
  });
  const inspection = useCodexInspection({
    state,
    dispatch,
    runTask,
    appendLog,
    currentTaskIdRef,
    resetRecoveredTask: taskRecovery.resetRecoveredTask,
    markCompletedTaskHandled: taskRecovery.markCompletedTaskHandled,
  });
  const trashActions = useInspectTrashActions({
    state,
    dispatch,
    appendLog,
    loadAuthSource: sourceLoader.loadAuthSource,
  });

  const metrics = useMemo(() => buildInspectionMetrics(state.summary), [state.summary]);
  const serverPaged = Boolean(state.resultCacheTaskId);
  const sorted = useMemo(
    () => (serverPaged ? state.summary?.results ?? [] : sortInspectionResults(state.summary, state.phase)),
    [serverPaged, state.phase, state.summary],
  );
  const filtered = useMemo(
    () => (serverPaged ? sorted : filterInspectionResults(sorted, state.processFilter, state.actionFilter)),
    [serverPaged, sorted, state.actionFilter, state.processFilter],
  );
  const filteredTotal = serverPaged ? state.resultFilteredTotal : filtered.length;
  const totalPages = serverPaged
    ? state.resultTotalPages
    : Math.max(1, Math.ceil(filtered.length / state.pageSize));
  const currentPage = Math.min(state.page, totalPages);
  const paged = useMemo(
    () =>
      serverPaged
        ? filtered
        : filtered.slice((currentPage - 1) * state.pageSize, currentPage * state.pageSize),
    [serverPaged, filtered, currentPage, state.pageSize],
  );
  const processOptions = buildProcessOptions(state.summary?.total ?? 0, metrics);
  const actionOptions = buildActionOptions(state.summary?.total ?? 0, metrics);
  const runStateText = inspectionRunStateText({
    loadingDirectory: state.loadingDirectory,
    phase: state.phase,
    busy,
  });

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
    loadAuthSource: sourceLoader.loadAuthSource,
    loadDirectory: sourceLoader.loadAuthSource,
    pickAuthSourceDirectory: sourceLoader.pickAuthSourceDirectory,
    pickDirectory: sourceLoader.pickAuthSourceDirectory,
    pickJsonFile: sourceLoader.pickJsonFile,
    inspectAccounts: inspection.inspectAccounts,
    cancelCurrentTask: inspection.cancelCurrentTask,
    moveItemsToTrash: trashActions.moveItemsToTrash,
    previewBulkMove: trashActions.previewBulkMove,
    moveBulkSelectionToTrash: trashActions.moveBulkSelectionToTrash,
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
    setPage: (value: number) =>
      dispatch({ type: "setPage", value: Math.max(1, Math.min(value, totalPages)) }),
    setPageSize: (value: number) => dispatch({ type: "setPageSize", value }),
    retryResultRecovery: () => dispatch({ type: "retryRestorePage" }),
  };
}

export type InspectController = ReturnType<typeof useInspectController>;

export { authSourceKind } from "./inspectState";

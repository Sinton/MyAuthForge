import { createContext, useCallback, useContext, useMemo, useRef, useState, type ReactNode } from "react";
import { isTaskCancelledError } from "../api/errors";
import { createAppLogEntry } from "../lib/logs";
import type { AppendLog, AppLogEntry, LogScope, RunTask, SharedSourceState, TabId, TaskSnapshot, WorkflowNavigate } from "../types";
import { APP_TABS, type AppTabDefinition } from "./tabs";
import { compactPath, sourceKindLabel } from "./sourceDisplay";
import { useBackendTasks } from "./useBackendTasks";
import { useProtocolGuard } from "./useProtocolGuard";
import { clientStorage } from "../platform/client";

const WORKFLOW_DISMISSED_STORAGE_KEY = "sub2api.workflow.dismissed";

type AppRuntimeValue = {
  tab: TabId;
  setTab: (tab: TabId) => void;
  currentTab: AppTabDefinition;
  busy: boolean;
  runTask: RunTask;
  log: AppLogEntry[];
  visibleLog: AppLogEntry[];
  appendLog: AppendLog;
  sharedSource: SharedSourceState | null;
  setSharedSource: (source: SharedSourceState | null) => void;
  navigateWithSource: WorkflowNavigate;
  showWorkflow: boolean;
  dismissWorkflow: () => void;
  sourceLabel: string;
  sourceKindText: string;
  backendTasks: TaskSnapshot[];
};

const AppRuntimeContext = createContext<AppRuntimeValue | null>(null);

export function AppRuntimeProvider({ children }: { children: ReactNode }) {
  const protocolError = useProtocolGuard();
  const [tab, setTab] = useState<TabId>("inspect");
  const [localBusy, setLocalBusy] = useState(false);
  const busyRef = useRef(false);
  const { tasks: backendTasks, hasBlockingTask } = useBackendTasks();
  const backendBusyRef = useRef(hasBlockingTask);
  const [showWorkflow, setShowWorkflow] = useState(readWorkflowVisible);
  const [log, setLog] = useState<AppLogEntry[]>([]);
  const [sharedSource, setSharedSource] = useState<SharedSourceState | null>(null);
  const currentTab = useMemo(() => APP_TABS.find((item) => item.id === tab) ?? APP_TABS[0], [tab]);
  const visibleLog = useMemo(() => log.filter((item) => item.scope === tab || item.scope === "app"), [log, tab]);
  const sourceLabel = sharedSource?.sourcePath ? compactPath(sharedSource.sourcePath) : "未选择来源";
  const sourceKindText = sourceKindLabel(sharedSource);
  const busy = localBusy || hasBlockingTask;
  backendBusyRef.current = hasBlockingTask;

  const appendLog: AppendLog = useCallback((message, level = "info", detail, scope = tab) => {
    setLog((items) => [createAppLogEntry(message, level, detail, scope), ...items].slice(0, 200));
  }, [tab]);

  const runTask: RunTask = useCallback(async (name, task, scope: LogScope = tab) => {
    if (busyRef.current || backendBusyRef.current) {
      appendLog(`任务进行中，已忽略重复操作：${name}`, "warning", undefined, scope);
      return undefined;
    }
    busyRef.current = true;
    setLocalBusy(true);
    appendLog(`开始：${name}`, "info", undefined, scope);
    try {
      const result = await task();
      appendLog(`完成：${name}`, "success", compactTaskDetail(result), scope);
      return result;
    } catch (error) {
      const cancelled = isTaskCancelledError(error);
      appendLog(
        `${cancelled ? "已取消" : "失败"}：${error instanceof Error ? error.message : String(error)}`,
        cancelled ? "warning" : "error",
        errorToLogDetail(error),
        scope,
      );
      throw error;
    } finally {
      busyRef.current = false;
      setLocalBusy(false);
    }
  }, [appendLog, tab]);

  const navigateWithSource: WorkflowNavigate = useCallback((nextTab, source) => {
    if (source !== undefined) setSharedSource(source);
    setTab(nextTab);
  }, []);

  const dismissWorkflow = useCallback(() => {
    setShowWorkflow(false);
    persistWorkflowDismissed();
  }, []);

  const value = useMemo<AppRuntimeValue>(() => ({
    tab,
    setTab,
    currentTab,
    busy,
    runTask,
    log,
    visibleLog,
    appendLog,
    sharedSource,
    setSharedSource,
    navigateWithSource,
    showWorkflow,
    dismissWorkflow,
    sourceLabel,
    sourceKindText,
    backendTasks,
  }), [
    appendLog,
    backendTasks,
    busy,
    currentTab,
    dismissWorkflow,
    log,
    navigateWithSource,
    runTask,
    sharedSource,
    showWorkflow,
    sourceKindText,
    sourceLabel,
    tab,
    visibleLog,
  ]);

  if (protocolError) throw protocolError;

  return (
    <AppRuntimeContext.Provider
      value={value}
    >
      {children}
    </AppRuntimeContext.Provider>
  );
}

export function useAppRuntime() {
  const context = useContext(AppRuntimeContext);
  if (!context) throw new Error("useAppRuntime must be used inside AppRuntimeProvider");
  return context;
}

function readWorkflowVisible() {
  return clientStorage.get(WORKFLOW_DISMISSED_STORAGE_KEY) !== "1";
}

function persistWorkflowDismissed() {
  clientStorage.set(WORKFLOW_DISMISSED_STORAGE_KEY, "1");
}

function compactTaskDetail(value: unknown) {
  if (!value || typeof value !== "object") return value;
  if (Array.isArray(value)) return { items: value.length };
  const source = value as Record<string, unknown>;
  const detail: Record<string, unknown> = {};
  for (const [key, item] of Object.entries(source)) {
    if (key === "results") {
      detail.results = Array.isArray(item) ? `${item.length} items` : "[omitted]";
    } else {
      detail[key] = item;
    }
  }
  return detail;
}

function errorToLogDetail(error: unknown) {
  if (error instanceof Error) {
    const commandError = error as Error & { code?: string; category?: string; retryable?: boolean };
    return {
      name: error.name,
      message: error.message,
      code: commandError.code,
      category: commandError.category,
      retryable: commandError.retryable,
    };
  }
  return { error: String(error) };
}

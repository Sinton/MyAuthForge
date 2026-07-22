import { createContext, useContext, useRef, useState, type ReactNode } from "react";
import { createAppLogEntry } from "../lib/logs";
import type { AppendLog, AppLogEntry, LogScope, RunTask, SharedSourceState, TabId, WorkflowNavigate } from "../types";
import { APP_TABS, type AppTabDefinition } from "./tabs";
import { compactPath, sourceKindLabel, sourceSummaryLabel } from "./sourceDisplay";

const WORKFLOW_DISMISSED_STORAGE_KEY = "sub2api.workflow.dismissed";

type AppRuntimeValue = {
  tab: TabId;
  setTab: (tab: TabId) => void;
  currentTab: AppTabDefinition;
  busy: boolean;
  runTask: RunTask;
  log: AppLogEntry[];
  visibleLog: AppLogEntry[];
  latestLog: string;
  appendLog: AppendLog;
  sharedSource: SharedSourceState | null;
  setSharedSource: (source: SharedSourceState | null) => void;
  navigateWithSource: WorkflowNavigate;
  showWorkflow: boolean;
  dismissWorkflow: () => void;
  sourceLabel: string;
  sourceKindText: string;
  sourceSummaryText: string;
};

const AppRuntimeContext = createContext<AppRuntimeValue | null>(null);

export function AppRuntimeProvider({ children }: { children: ReactNode }) {
  const [tab, setTab] = useState<TabId>("inspect");
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const [showWorkflow, setShowWorkflow] = useState(readWorkflowVisible);
  const [log, setLog] = useState<AppLogEntry[]>([createAppLogEntry("Sub2API Forge 就绪。", "success", undefined, "app")]);
  const [sharedSource, setSharedSource] = useState<SharedSourceState | null>(null);
  const currentTab = APP_TABS.find((item) => item.id === tab) ?? APP_TABS[0];
  const visibleLog = log.filter((item) => item.scope === tab || item.scope === "app");
  const latestLog = visibleLog[0]?.message ?? "等待任务";
  const sourceLabel = sharedSource?.sourcePath ? compactPath(sharedSource.sourcePath) : "未选择来源";
  const sourceKindText = sourceKindLabel(sharedSource);
  const sourceSummaryText = sourceSummaryLabel(sharedSource);

  const appendLog: AppendLog = (message, level = "info", detail, scope = tab) => {
    setLog((items) => [createAppLogEntry(message, level, detail, scope), ...items].slice(0, 200));
  };

  const runTask: RunTask = async (name, task, scope: LogScope = tab) => {
    if (busyRef.current) {
      appendLog(`任务进行中，已忽略重复操作：${name}`, "warning", undefined, scope);
      return undefined;
    }
    busyRef.current = true;
    setBusy(true);
    appendLog(`开始：${name}`, "info", undefined, scope);
    try {
      const result = await task();
      appendLog(`完成：${name}`, "success", compactTaskDetail(result), scope);
      return result;
    } catch (error) {
      appendLog(`失败：${error instanceof Error ? error.message : String(error)}`, "error", errorToLogDetail(error), scope);
      throw error;
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  };

  const navigateWithSource: WorkflowNavigate = (nextTab, source) => {
    if (source !== undefined) setSharedSource(source);
    setTab(nextTab);
  };

  const dismissWorkflow = () => {
    setShowWorkflow(false);
    persistWorkflowDismissed();
  };

  return (
    <AppRuntimeContext.Provider
      value={{
        tab,
        setTab,
        currentTab,
        busy,
        runTask,
        log,
        visibleLog,
        latestLog,
        appendLog,
        sharedSource,
        setSharedSource,
        navigateWithSource,
        showWorkflow,
        dismissWorkflow,
        sourceLabel,
        sourceKindText,
        sourceSummaryText,
      }}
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
  if (typeof localStorage === "undefined") return true;
  return localStorage.getItem(WORKFLOW_DISMISSED_STORAGE_KEY) !== "1";
}

function persistWorkflowDismissed() {
  if (typeof localStorage === "undefined") return;
  localStorage.setItem(WORKFLOW_DISMISSED_STORAGE_KEY, "1");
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
    return {
      name: error.name,
      message: error.message,
    };
  }
  return { error: String(error) };
}

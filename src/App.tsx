import { useRef, useState, type ReactNode } from "react";
import {
  ArrowLeftRight,
  Circle,
  FolderSearch,
  Github,
  Radar,
  RefreshCw,
  Scissors,
} from "lucide-react";
import clsx from "clsx";
import { LogPanel, RecommendedWorkflow } from "./components/ui";
import { ConvertPanel } from "./features/convert/ConvertPanel";
import { InspectPage } from "./features/inspect/InspectPage";
import { ScanPanel } from "./features/scan/ScanPanel";
import { SplitPanel } from "./features/split/SplitPanel";
import { createAppLogEntry } from "./lib/logs";
import type { AppendLog, AppLogEntry, LogScope, SharedSourceState, TabId, WorkflowNavigate } from "./types";

const TABS: Array<{ id: TabId; label: string; shortLabel: string; description: string; icon: ReactNode }> = [
  { id: "inspect", label: "Codex 账号巡检", shortLabel: "巡检", description: "本地认证文件健康度与额度探测", icon: <Radar /> },
  { id: "convert", label: "账号 JSON 互转", shortLabel: "互转", description: "CPA / Token 与 Sub2API 格式互转", icon: <ArrowLeftRight /> },
  { id: "scan", label: "目录预检", shortLabel: "预检", description: "统计目录 JSON 数量与来源类型", icon: <FolderSearch /> },
  { id: "split", label: "Sub2API 分片", shortLabel: "分片", description: "把超大 Sub2API 文件拆成小片", icon: <Scissors /> },
];

export function App() {
  const [tab, setTab] = useState<TabId>("inspect");
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const [showWorkflow, setShowWorkflow] = useState(() => (typeof localStorage === "undefined" ? true : localStorage.getItem("sub2api.workflow.dismissed") !== "1"));
  const [log, setLog] = useState<AppLogEntry[]>([createAppLogEntry("Sub2API Forge 就绪。", "success", undefined, "app")]);
  const [sharedSource, setSharedSource] = useState<SharedSourceState | null>(null);
  const currentTab = TABS.find((item) => item.id === tab) ?? TABS[0];
  const visibleLog = log.filter((item) => item.scope === tab || item.scope === "app");
  const latestLog = visibleLog[0]?.message ?? "等待任务";
  const sourceLabel = sharedSource?.sourcePath ? compactPath(sharedSource.sourcePath) : "未选择来源";
  const sourceKindText = sharedSource?.sourceKind === "file" ? "JSON 文件" : sharedSource?.sourceKind === "directory" ? "文件夹" : "未绑定";
  const sourceSummaryText = formatSourceSummary(sharedSource);

  const appendLog: AppendLog = (message, level = "info", detail, scope = tab) => {
    setLog((items) => [createAppLogEntry(message, level, detail, scope), ...items].slice(0, 200));
  };

  const runTask = async <T,>(name: string, task: () => Promise<T>, scope: LogScope = tab) => {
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
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("sub2api.workflow.dismissed", "1");
    }
  };

  return (
    <main className="app-shell client-desktop-shell">
      <section className="client-shell" aria-label="Sub2API Forge 桌面工作台">
        <aside className="client-nav" aria-label="功能导航">
          <header className="client-nav-head">
            <span className="client-brand-mark" aria-hidden="true">
              <Radar size={20} />
            </span>
            <div>
              <span>Sub2API Forge</span>
              <strong>本地账号工具箱</strong>
            </div>
          </header>
          <nav className="client-nav-list">
            {TABS.map((item) => (
              <button key={item.id} type="button" className={clsx("client-nav-item", tab === item.id && "active")} onClick={() => setTab(item.id)}>
                <span className="client-nav-icon">{item.icon}</span>
                <span className="client-nav-copy">
                  <strong>{item.shortLabel}</strong>
                  <small>{item.description}</small>
                </span>
              </button>
            ))}
          </nav>

          <section className="client-source-card" title={sharedSource?.sourcePath}>
            <span>当前来源</span>
            <strong>{sourceLabel}</strong>
            <small>{sourceKindText}</small>
            {sourceSummaryText && <em>{sourceSummaryText}</em>}
          </section>

          <section className="client-runtime-card">
            <span className={clsx("tool-status-pill", busy && "busy")}>
              <Circle size={8} fill="currentColor" />
              {busy ? "任务运行中" : "就绪"}
            </span>
            <p>{busy ? "任务执行期间会锁定重复操作。" : "本地处理，不接入外部管理接口。"}</p>
          </section>

          <div className="client-nav-fill" aria-hidden="true" />
          <footer className="client-nav-tools" aria-label="工具操作">
            <button type="button" title="重新加载" aria-label="重新加载" onClick={() => window.location.reload()}>
              <RefreshCw size={15} />
              <span>刷新</span>
            </button>
            <button type="button" title="GitHub" aria-label="GitHub" onClick={() => window.open("https://github.com/seakee/CPA-Manager-Plus", "_blank")}>
              <Github size={15} />
              <span>源码</span>
            </button>
          </footer>
        </aside>

        <section className="client-main">
          <header className="client-content-head">
            <div>
              <span>当前工作区</span>
              <h1>{currentTab.label}</h1>
            </div>
            <div className="client-content-meta">
              <span>{sourceKindText}</span>
              <strong title={sharedSource?.sourcePath}>{sourceLabel}</strong>
            </div>
          </header>

          <section className="client-workspace">
            {showWorkflow && <RecommendedWorkflow onNavigate={(nextTab) => setTab(nextTab)} onDismiss={dismissWorkflow} />}
            {tab === "inspect" && <InspectPage runTask={runTask} busy={busy} appendLog={appendLog} sharedSource={sharedSource} />}
            {tab === "convert" && (
              <ConvertPanel busy={busy} runTask={runTask} appendLog={appendLog} sharedSource={sharedSource} onSharedSourceChange={setSharedSource} onNavigate={navigateWithSource} />
            )}
            {tab === "scan" && <ScanPanel busy={busy} runTask={runTask} sharedSource={sharedSource} onSharedSourceChange={setSharedSource} onNavigate={navigateWithSource} />}
            {tab === "split" && <SplitPanel busy={busy} runTask={runTask} sharedSource={sharedSource} onSharedSourceChange={setSharedSource} onNavigate={navigateWithSource} />}
          </section>

          <LogPanel log={visibleLog} scopeLabel={currentTab.label} />
          <footer className="client-statusbar">
            <span>{busy ? "正在执行任务，已锁定重复操作" : "本地工具模式"}</span>
            <strong>{latestLog}</strong>
          </footer>
        </section>
      </section>
    </main>
  );
}

function compactPath(value: string) {
  const normalized = value.replace(/\//g, "\\");
  const parts = normalized.split("\\").filter(Boolean);
  if (parts.length <= 3) return normalized;
  return `…\\${parts.slice(-3).join("\\")}`;
}

function formatSourceSummary(source: SharedSourceState | null) {
  if (!source?.sourceSummary) return "";
  const { jsonFiles, totalFiles, directories } = source.sourceSummary;
  const chunks = [];
  if (typeof jsonFiles === "number") chunks.push(`${jsonFiles} JSON`);
  if (typeof totalFiles === "number") chunks.push(`${totalFiles} 文件`);
  if (typeof directories === "number") chunks.push(`${directories} 目录`);
  return chunks.join(" · ");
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

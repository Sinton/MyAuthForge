import { useMemo, useState } from "react";
import clsx from "clsx";
import { Check, ChevronDown, ChevronRight, ChevronUp, Clipboard, FileJson } from "lucide-react";
import { countLogLevels, formatLogEntries, LOG_LEVEL_LABELS, serializeLogDetail } from "../../lib/logs";
import type { AppLogEntry, LogLevel } from "../../types";

type LogFilter = LogLevel | "all";
type LogDetailMode = "viewer" | "raw";

type LogPanelProps = {
  log: AppLogEntry[];
  scopeLabel: string;
  initialCollapsed?: boolean;
};

const LOG_COLLAPSED_STORAGE_KEY = "sub2api.logPanel.collapsed";
const FILTERS: LogFilter[] = ["all", "info", "success", "warning", "error"];

export function LogPanel({ log, scopeLabel, initialCollapsed }: LogPanelProps) {
  const [filter, setFilter] = useState<LogFilter>("all");
  const [copied, setCopied] = useState(false);
  const [collapsed, setCollapsed] = useState(() => initialCollapsed ?? readStoredCollapsed());
  const counts = useMemo(() => countLogLevels(log), [log]);
  const visibleLog = filter === "all" ? log : log.filter((entry) => entry.level === filter);
  const latestEntry = log[log.length - 1];

  const toggleCollapsed = () => {
    setCollapsed((value) => {
      const next = !value;
      persistCollapsed(next);
      return next;
    });
  };

  const copyLogs = async () => {
    if (!log.length || typeof navigator === "undefined" || !navigator.clipboard) return;
    try {
      await navigator.clipboard.writeText(formatLogEntries(log));
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1200);
    } catch {
      setCopied(false);
    }
  };

  return (
    <section className={clsx("log-panel", "log-drawer", collapsed ? "collapsed" : "expanded")}>
      <div className="log-panel-head">
        <div className="log-title">
          <FileJson size={16} />
          <div>
            <strong>运行日志</strong>
            <span>{scopeLabel} · 本地诊断记录</span>
          </div>
          <span className="log-count-badge">{log.length}</span>
        </div>
        {collapsed && (
          <div className="log-collapsed-preview" title={latestEntry?.message ?? "暂无运行日志"}>
            {latestEntry?.message ?? "暂无运行日志"}
          </div>
        )}
        {!collapsed && (
          <div className="log-toolbar">
            <div className="log-filter-group" role="tablist" aria-label="运行日志级别筛选">
              {FILTERS.map((item) => (
                <button
                  key={item}
                  type="button"
                  role="tab"
                  aria-selected={filter === item}
                  className={clsx("log-filter-button", filter === item && "active")}
                  onClick={() => setFilter(item)}
                >
                  {LOG_LEVEL_LABELS[item]}
                  <span>{counts[item]}</span>
                </button>
              ))}
            </div>
            <div className="log-toolbar-actions">
              <button type="button" className="log-tool-button" onClick={copyLogs} disabled={log.length === 0}>
                {copied ? <Check size={14} /> : <Clipboard size={14} />}
                {copied ? "已复制" : "复制全部"}
              </button>
            </div>
          </div>
        )}
        <button
          type="button"
          className="log-drawer-toggle"
          onClick={toggleCollapsed}
          disabled={log.length === 0}
          aria-expanded={!collapsed}
          aria-label={collapsed ? "展开运行日志" : "收起运行日志"}
        >
          {collapsed ? <ChevronUp size={14} /> : <ChevronDown size={14} />}
          <span>{collapsed ? "展开" : "收起"}</span>
        </button>
      </div>

      {!collapsed && (
        <div className="log-drawer-body">
          {log.length === 0 ? (
            <div className="log-empty">暂无运行日志，执行加载目录或开始巡检后会在这里显示诊断记录。</div>
          ) : (
            <div className="log-list">
              {visibleLog.length > 0 ? (
                visibleLog.map((entry) => <LogRow key={entry.id} entry={entry} />)
              ) : (
                <div className="log-empty compact">当前筛选下暂无日志。</div>
              )}
            </div>
          )}
        </div>
      )}
    </section>
  );
}

function LogRow({ entry }: { entry: AppLogEntry }) {
  const detail = serializeLogDetail(entry.detail);
  return (
    <div className={clsx("log-row", `log-${entry.level}`)}>
      <span className="log-time">{formatLogTime(entry.createdAtMs)}</span>
      <span className="log-message">
        {entry.message}
        {detail && <LogDetailPanel detail={entry.detail} rawDetail={detail} />}
      </span>
    </div>
  );
}

function LogDetailPanel({ detail, rawDetail }: { detail: unknown; rawDetail: string }) {
  const [mode, setMode] = useState<LogDetailMode>("viewer");
  const viewerValue = resolveJsonViewerValue(detail);
  const canRenderViewer = viewerValue !== undefined;
  const activeMode = canRenderViewer ? mode : "raw";

  return (
    <details className="log-detail-panel">
      <summary>
        <ChevronRight size={13} />
        查看详情
      </summary>
      <div className="log-detail-body">
        {canRenderViewer && (
          <div className="log-detail-switch" aria-label="日志详情显示模式">
            <button type="button" className={clsx(activeMode === "viewer" && "active")} onClick={() => setMode("viewer")}>
              结构化
            </button>
            <button type="button" className={clsx(activeMode === "raw" && "active")} onClick={() => setMode("raw")}>
              原始
            </button>
          </div>
        )}
        {activeMode === "viewer" && canRenderViewer ? (
          <JsonViewer value={viewerValue} />
        ) : (
          <pre className="log-detail raw">{rawDetail}</pre>
        )}
      </div>
    </details>
  );
}

function JsonViewer({ value }: { value: unknown }) {
  return (
    <div className="json-viewer">
      <JsonNode value={value} />
    </div>
  );
}

function JsonNode({ name, value }: { name?: string | number; value: unknown }) {
  if (Array.isArray(value)) {
    return <JsonBranch name={name} entries={value.map((entryValue, index) => [index, entryValue] as const)} openToken="[" closeToken="]" />;
  }
  if (value !== null && typeof value === "object") {
    return <JsonBranch name={name} entries={Object.entries(value as Record<string, unknown>)} openToken="{" closeToken="}" />;
  }

  return (
    <div className="json-line">
      <JsonKey name={name} />
      <JsonPrimitive value={value} />
    </div>
  );
}

function JsonBranch({
  name,
  entries,
  openToken,
  closeToken,
}: {
  name?: string | number;
  entries: ReadonlyArray<readonly [string | number, unknown]>;
  openToken: "{" | "[";
  closeToken: "}" | "]";
}) {
  if (entries.length === 0) {
    return (
      <div className="json-line">
        <JsonKey name={name} />
        <span className="json-bracket">{openToken}{closeToken}</span>
      </div>
    );
  }

  return (
    <div className="json-branch">
      <div className="json-line">
        <JsonKey name={name} />
        <span className="json-bracket">{openToken}</span>
      </div>
      <div className="json-children">
        {entries.map(([entryName, entryValue]) => (
          <JsonNode key={entryName} name={entryName} value={entryValue} />
        ))}
      </div>
      <div className="json-line">
        <span className="json-bracket">{closeToken}</span>
      </div>
    </div>
  );
}

function JsonKey({ name }: { name?: string | number }) {
  if (name === undefined) return null;
  return <span className="json-key">{typeof name === "number" ? name : `"${name}"`}: </span>;
}

function JsonPrimitive({ value }: { value: unknown }) {
  if (value === null) return <span className="json-null">null</span>;
  if (typeof value === "number") return <span className="json-number">{value}</span>;
  if (typeof value === "boolean") return <span className="json-boolean">{String(value)}</span>;
  return <span className="json-string">{JSON.stringify(String(value))}</span>;
}

function resolveJsonViewerValue(detail: unknown) {
  if (detail === undefined || detail === null) return undefined;
  if (typeof detail === "string") {
    try {
      return JSON.parse(detail);
    } catch {
      return undefined;
    }
  }
  return detail;
}

function readStoredCollapsed() {
  if (typeof window === "undefined") return true;
  try {
    const stored = window.localStorage.getItem(LOG_COLLAPSED_STORAGE_KEY);
    return stored == null ? true : stored === "true";
  } catch {
    return true;
  }
}

function persistCollapsed(value: boolean) {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(LOG_COLLAPSED_STORAGE_KEY, String(value));
  } catch {
    // Ignore storage failures; the UI state still changes in memory.
  }
}

function formatLogTime(value: number) {
  return new Date(value).toLocaleTimeString(undefined, {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

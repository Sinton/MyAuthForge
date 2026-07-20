import { useState, type ReactNode } from "react";
import clsx from "clsx";
import { AlertTriangle, CheckCircle2, Clipboard, FileJson, Info, ListChecks, XCircle } from "lucide-react";
import type { TaskFileItem, TaskIssue } from "../../types";
import { ResultCard } from "./ResultCard";

export type TaskMetricItem = {
  label: string;
  value: number | string;
  tone?: "blue" | "green" | "amber" | "red" | "muted";
  helper?: string;
};

type TaskResultCardProps = {
  title: string;
  description?: string;
  conclusion?: {
    tone: "success" | "warning" | "error" | "info";
    title: string;
    description?: string;
  };
  metrics?: TaskMetricItem[];
  files?: TaskFileItem[];
  issues?: TaskIssue[];
  raw?: unknown;
  emptyText?: string;
  children?: ReactNode;
};

export function TaskResultCard({ title, description, conclusion, metrics = [], files = [], issues = [], raw, emptyText, children }: TaskResultCardProps) {
  const hasContent = metrics.length > 0 || files.length > 0 || issues.length > 0 || raw !== undefined || Boolean(children);
  const conclusionIcon = conclusion?.tone === "error" ? <XCircle size={17} /> : conclusion?.tone === "warning" ? <AlertTriangle size={17} /> : conclusion?.tone === "info" ? <Info size={17} /> : <CheckCircle2 size={17} />;

  return (
    <section className="task-result-card">
      {conclusion && (
        <div className={clsx("task-conclusion", conclusion.tone)}>
          <span>{conclusionIcon}</span>
          <div>
            <strong>{conclusion.title}</strong>
            {conclusion.description && <p>{conclusion.description}</p>}
          </div>
        </div>
      )}

      <div className="task-result-head">
        <span className="task-result-icon">
          <CheckCircle2 size={18} />
        </span>
        <div>
          <h3>{title}</h3>
          {description && <p>{description}</p>}
        </div>
      </div>

      {!hasContent && emptyText && <div className="task-empty-state">{emptyText}</div>}

      {metrics.length > 0 && (
        <div className="task-summary-grid">
          {metrics.map((metric) => (
            <div key={`${metric.label}-${metric.value}`} className={clsx("task-summary-item", metric.tone ?? "blue")}>
              <span>{metric.label}</span>
              <strong>{metric.value}</strong>
              {metric.helper && <small>{metric.helper}</small>}
            </div>
          ))}
        </div>
      )}

      {issues.length > 0 && (
        <div className="task-issue-list" aria-label="任务问题列表">
          <div className="task-section-label">
            <AlertTriangle size={15} />
            问题与提醒
          </div>
          {issues.map((issue, index) => (
            <div key={`${issue.message}-${index}`} className={clsx("task-issue", issue.tone ?? "warning")}>
              {issue.message}
            </div>
          ))}
        </div>
      )}

      {files.length > 0 && (
        <div className="task-file-list" aria-label="生成文件列表">
          <div className="task-section-label">
            <ListChecks size={15} />
            文件清单
          </div>
          {files.map((file, index) => (
            <FileRow key={`${file.path ?? file.name ?? "file"}-${index}`} file={file} />
          ))}
        </div>
      )}

      {children}

      {raw !== undefined && <ResultCard result={raw} title="查看原始结果 / 调试信息" />}
    </section>
  );
}

function FileRow({ file }: { file: TaskFileItem }) {
  const [copied, setCopied] = useState(false);
  const copyValue = file.path ?? file.content ?? file.name ?? "";
  const displayName = file.name ?? file.path?.split(/[\\/]/).pop() ?? "inline.json";

  const copy = async () => {
    if (!copyValue || typeof navigator === "undefined" || !navigator.clipboard) return;
    try {
      await navigator.clipboard.writeText(copyValue);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1200);
    } catch {
      setCopied(false);
    }
  };

  return (
    <div className="task-file-row">
      <span className="task-file-icon">
        <FileJson size={15} />
      </span>
      <div className="task-file-copy">
        <strong>{displayName}</strong>
        <small>{file.path ?? (file.content ? "内存生成，未写入磁盘" : "未提供路径")}</small>
      </div>
      <button type="button" className="secondary compact" onClick={copy} disabled={!copyValue}>
        <Clipboard size={14} />
        {copied ? "已复制" : "复制"}
      </button>
    </div>
  );
}

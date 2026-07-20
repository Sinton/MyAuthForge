import type { InspectTaskProgress } from "../../types";

type InspectProgressPanelProps = {
  progress: InspectTaskProgress | null;
  concurrency?: number;
};

export function InspectProgressPanel({ progress, concurrency = 1 }: InspectProgressPanelProps) {
  if (!progress) return null;

  const percent = progress.total > 0 ? Math.min(100, Math.round((progress.processed / progress.total) * 100)) : 0;
  const pending = Math.max(0, progress.total - progress.processed);
  const title = progress.kind === "auth-registry" ? "加载进度" : "巡检进度";
  const progressText = progress.total > 0 ? `已完成 ${progress.processed} / ${progress.total}` : "准备中";
  const activeCount = progress.phase === "completed" || progress.total === 0 ? 0 : Math.min(Math.max(1, concurrency), pending);
  const activeText = progress.phase === "completed" ? "已完成" : `进行中 ${activeCount}`;

  return (
    <div className="run-progress-card" aria-label={`${title} ${percent}%`}>
      <div className="run-progress-head">
        <strong>{title}</strong>
        <span>{percent}%</span>
      </div>
      <div className="run-progress-track">
        <span style={{ width: `${percent}%` }} />
      </div>
      <div className="run-progress-meta">
        <span>{progressText}</span>
        <span>{activeText}</span>
        {progress.total > 0 && <span>待处理 {pending}</span>}
        <span>{progress.message}</span>
      </div>
    </div>
  );
}

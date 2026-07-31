import { CircleStop } from "lucide-react";
import { taskPerformanceStats } from "../../lib/tasks";
import type { TaskProgressEvent } from "../../types";

type TaskProgressStat = {
  label: string;
  value: string | number;
};

type TaskProgressCardProps = {
  title: string;
  progress: TaskProgressEvent;
  stats?: TaskProgressStat[];
  className?: string;
  progressLabel?: string;
  onCancel?: () => void | Promise<void>;
};

export function TaskProgressCard({ title, progress, stats = [], className = "", progressLabel, onCancel }: TaskProgressCardProps) {
  const percent = progress.total > 0 ? Math.min(100, Math.round((progress.processed / progress.total) * 100)) : 0;
  const pending = Math.max(0, progress.total - progress.processed);
  const performanceStats = taskPerformanceStats(progress.performance);

  return (
    <div className={`run-progress-card ${className}`.trim()} aria-label={`${title} ${percent}%`}>
      <div className="run-progress-head">
        <strong>{title}</strong>
        <div className="run-progress-head-actions">
          <span>{percent}%</span>
          {onCancel && progress.phase !== "completed" && (
            <button type="button" className="progress-cancel-button" onClick={() => void onCancel()} disabled={progress.phase === "cancelling"}>
              <CircleStop size={13} />
              {progress.phase === "cancelling" ? "正在取消" : "取消任务"}
            </button>
          )}
        </div>
      </div>
      <div className="run-progress-track">
        <span style={{ width: `${percent}%` }} />
      </div>
      <div className="run-progress-meta">
        <span>{progressLabel ?? (progress.total > 0 ? `已处理 ${progress.processed} / ${progress.total}` : "正在读取来源")}</span>
        {stats.map((stat) => (
          <span key={stat.label}>{stat.label} {stat.value}</span>
        ))}
        {performanceStats.map((stat) => (
          <span key={stat.label} title={stat.helper}>{stat.label} {stat.value}</span>
        ))}
        {progress.total > 0 && <span>待处理 {pending}</span>}
        <span>{progress.message}</span>
      </div>
    </div>
  );
}

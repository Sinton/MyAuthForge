import { TaskProgressCard } from "../../components/ui";
import type { InspectTaskProgress } from "../../types";

type InspectProgressPanelProps = {
  progress: InspectTaskProgress | null;
  concurrency?: number;
  onCancel?: () => void | Promise<void>;
};

export function InspectProgressPanel({ progress, concurrency = 1, onCancel }: InspectProgressPanelProps) {
  if (!progress) return null;

  const pending = Math.max(0, progress.total - progress.processed);
  const title = progress.kind === "auth-registry" ? "加载进度" : "巡检进度";
  const activeCount = progress.phase === "completed" || progress.total === 0 ? 0 : Math.min(Math.max(1, concurrency), pending);
  const activeText = progress.phase === "completed" ? "已完成" : `进行中 ${activeCount}`;
  const progressLabel = progress.total > 0 ? `已完成 ${progress.processed} / ${progress.total}` : "准备中";

  return <TaskProgressCard title={title} progress={progress} progressLabel={progressLabel} stats={[{ label: "状态", value: activeText }]} onCancel={onCancel} />;
}

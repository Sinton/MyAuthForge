import { AlertTriangle, ShieldAlert } from "lucide-react";
import type { OutputConflictSummary } from "../../types";

type OverwriteConfirmDialogProps = {
  summary: OutputConflictSummary | null;
  busy?: boolean;
  onCancel: () => void;
  onConfirm: () => void;
};

export function OverwriteConfirmDialog({ summary, busy = false, onCancel, onConfirm }: OverwriteConfirmDialogProps) {
  if (!summary || summary.conflicts.length === 0) return null;
  const visibleItems = summary.conflicts.slice(0, 8);
  const hiddenCount = summary.conflicts.length - visibleItems.length;
  const blockingCount = summary.conflicts.filter((item) => !item.overwritable).length;
  const hasBlockingConflict = blockingCount > 0;

  return (
    <div className="confirm-overlay" role="presentation">
      <section className="confirm-dialog" role="dialog" aria-modal="true" aria-labelledby="overwrite-confirm-title">
        <div className="confirm-head">
          <span className="confirm-icon">
            <ShieldAlert size={20} />
          </span>
          <div>
            <h3 id="overwrite-confirm-title">{hasBlockingConflict ? "检测到不可覆盖的输出冲突" : "检测到输出文件冲突"}</h3>
            <p>
              {hasBlockingConflict
                ? `有 ${blockingCount} 个路径会在同一任务中被重复写入，继续执行会丢失账号数据。`
                : "继续执行会覆盖已有文件，但不会合并或删除来源账号。"}
            </p>
          </div>
        </div>

        <div className="confirm-summary">
          <strong>{summary.conflicts.length}</strong>
          <span>个冲突路径 / 已检查 {summary.checked_paths} 个将写入路径</span>
        </div>

        <div className="confirm-list">
          {visibleItems.map((item) => (
            <div key={`${item.path}-${item.source}`} className="confirm-row">
              <AlertTriangle size={15} />
              <div>
                <strong>{item.source}</strong>
                <span>{item.path}</span>
                <small>{item.message}</small>
              </div>
            </div>
          ))}
          {hiddenCount > 0 && <div className="confirm-more">还有 {hiddenCount} 个冲突路径未展示</div>}
        </div>

        <div className="confirm-actions">
          <button type="button" className="secondary" onClick={onCancel} disabled={busy}>
            修改路径
          </button>
          <button type="button" className="danger-button" onClick={onConfirm} disabled={busy || hasBlockingConflict}>
            {hasBlockingConflict ? "无法继续覆盖" : "继续覆盖"}
          </button>
        </div>
      </section>
    </div>
  );
}

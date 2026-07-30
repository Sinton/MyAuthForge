import { ShieldAlert, UserRoundX } from "lucide-react";
import type { InspectBulkPreview } from "../../types";

type InspectBulkConfirmDialogProps = {
  preview: InspectBulkPreview | null;
  label: string;
  busy: boolean;
  onCancel: () => void;
  onConfirm: () => void;
};

export function InspectBulkConfirmDialog({ preview, label, busy, onCancel, onConfirm }: InspectBulkConfirmDialogProps) {
  if (!preview) return null;

  return (
    <div className="confirm-overlay" role="presentation">
      <section className="confirm-dialog" role="dialog" aria-modal="true" aria-labelledby="inspect-bulk-confirm-title">
        <div className="confirm-head">
          <span className="confirm-icon">
            <ShieldAlert size={20} />
          </span>
          <div>
            <h3 id="inspect-bulk-confirm-title">确认{label}？</h3>
            <p>后端已按本次巡检结果重新计算选择范围。确认后会把认证 JSON 移入废纸箱目录，不会永久删除。</p>
          </div>
        </div>

        <div className="confirm-summary">
          <strong>{preview.movable_files}</strong>
          <span>
            个可移动文件 / 匹配 {preview.matching_results} 条结果
            {preview.skipped_results > 0 ? ` / ${preview.skipped_results} 条重复或无效路径将跳过` : ""}
          </span>
        </div>

        {preview.sample_accounts.length > 0 && (
          <div className="confirm-list">
            {preview.sample_accounts.map((account) => (
              <div className="confirm-row" key={account}>
                <UserRoundX size={15} />
                <div>
                  <strong>{account}</strong>
                  <small>账号样例，仅展示前 {Math.min(5, preview.sample_accounts.length)} 条</small>
                </div>
              </div>
            ))}
          </div>
        )}

        <div className="confirm-actions">
          <button type="button" className="secondary" onClick={onCancel} disabled={busy}>
            取消
          </button>
          <button type="button" className="danger-button" onClick={onConfirm} disabled={busy || preview.movable_files === 0}>
            {busy ? "正在移动…" : `移动 ${preview.movable_files} 个文件`}
          </button>
        </div>
      </section>
    </div>
  );
}

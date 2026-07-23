import { AlertTriangle, Files } from "lucide-react";

type LargeOutputConfirmDialogProps = {
  accounts: number;
  chunkSize: number;
  busy: boolean;
  onCancel: () => void;
  onContinueSingle: () => void;
  onSwitchToChunks: () => void;
};

export function LargeOutputConfirmDialog({ accounts, chunkSize, busy, onCancel, onContinueSingle, onSwitchToChunks }: LargeOutputConfirmDialogProps) {
  if (accounts <= 0) return null;
  const estimatedParts = Math.ceil(accounts / Math.max(1, chunkSize));

  return (
    <div className="confirm-overlay" role="presentation">
      <section className="confirm-dialog large-output-dialog" role="dialog" aria-modal="true" aria-labelledby="large-output-title">
        <div className="confirm-head">
          <span className="confirm-icon">
            <AlertTriangle size={22} />
          </span>
          <div>
            <h3 id="large-output-title">单个文件将包含 {accounts} 个账号</h3>
            <p>继续会生成一个较大的 Sub2API JSON；也可以改为每 {chunkSize} 个账号分片，预计生成 {estimatedParts} 个文件。</p>
          </div>
        </div>
        <div className="large-output-summary">
          <Files size={16} />
          单文件模式不会自动拆分，只有选择“改为分片”才会生成 part 文件。
        </div>
        <div className="confirm-actions large-output-actions">
          <button type="button" className="secondary" onClick={onCancel} disabled={busy}>取消</button>
          <button type="button" className="secondary" onClick={onContinueSingle} disabled={busy}>继续单个文件</button>
          <button type="button" className="primary" onClick={onSwitchToChunks} disabled={busy}>改为每 {chunkSize} 个分片</button>
        </div>
      </section>
    </div>
  );
}

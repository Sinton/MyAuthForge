import { AlertTriangle, CheckCircle2, FileJson, LoaderCircle, Users } from "lucide-react";
import type { ReactNode } from "react";
import type { OutputConflictSummary } from "../../types";
import type { ConvertMode } from "./ConvertSourcePicker";

type ConvertSourceSummaryProps = {
  mode: ConvertMode;
  loading: boolean;
  summary: OutputConflictSummary | null;
  error: string;
};

export function ConvertSourceSummary({ mode, loading, summary, error }: ConvertSourceSummaryProps) {
  if (!loading && !summary && !error) return null;

  if (loading) {
    return (
      <section className="convert-source-summary loading" aria-live="polite">
        <LoaderCircle size={17} className="spin" />
        <div>
          <strong>正在解析来源</strong>
          <span>校验 JSON 并统计可处理账号，不会写入文件。</span>
        </div>
      </section>
    );
  }

  if (error) {
    return (
      <section className="convert-source-summary error" aria-live="polite">
        <AlertTriangle size={17} />
        <div>
          <strong>来源无法解析</strong>
          <span>{error}</span>
        </div>
      </section>
    );
  }

  if (!summary) return null;
  const accounts = summary.accounts ?? 0;
  const skippedInvalid = summary.skipped_invalid ?? 0;
  const duplicates = summary.duplicates_skipped ?? 0;
  const sourceFiles = (summary.source_files ?? 0) + (summary.source_contents ?? 0);
  const usableAccounts = mode === "toCpa" ? Math.max(0, accounts - skippedInvalid) : accounts;
  const hasWarnings = skippedInvalid > 0 || duplicates > 0;

  return (
    <section className={`convert-source-summary ready${hasWarnings ? " warning" : ""}`} aria-live="polite">
      <header>
        {hasWarnings ? <AlertTriangle size={17} /> : <CheckCircle2 size={17} />}
        <div>
          <strong>{hasWarnings ? "来源已解析，存在需要跳过的数据" : "来源已解析，可以继续转换"}</strong>
          <span>{mode === "toSub2api" ? "统计结果来自实际 CPA/Token 解析规则。" : "统计结果来自 Sub2API accounts 数组。"}</span>
        </div>
      </header>
      <div className="convert-source-summary-grid">
        <SummaryMetric icon={<FileJson size={15} />} label="解析 JSON" value={sourceFiles} />
        <SummaryMetric icon={<Users size={15} />} label={mode === "toSub2api" ? "可转换账号" : "账号总数"} value={accounts} tone="green" />
        {mode === "toCpa" && <SummaryMetric icon={<CheckCircle2 size={15} />} label="可导出账号" value={usableAccounts} tone="green" />}
        <SummaryMetric icon={<AlertTriangle size={15} />} label={mode === "toCpa" ? "缺少邮箱" : "无效跳过"} value={skippedInvalid} tone={skippedInvalid ? "amber" : "muted"} />
        {mode === "toSub2api" && <SummaryMetric icon={<Users size={15} />} label="重复跳过" value={duplicates} tone={duplicates ? "amber" : "muted"} />}
      </div>
    </section>
  );
}

function SummaryMetric({ icon, label, value, tone = "default" }: { icon: ReactNode; label: string; value: number; tone?: "default" | "green" | "amber" | "muted" }) {
  return (
    <div className={`convert-source-summary-metric ${tone}`}>
      <span>{icon}</span>
      <small>{label}</small>
      <strong>{value}</strong>
    </div>
  );
}

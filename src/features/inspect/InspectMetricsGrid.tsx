import { Activity, Check, Inbox, RotateCcw, Shield, Trash2 } from "lucide-react";
import type { InspectController } from "./useInspectController";
import { InspectMetric } from "./InspectMetric";

type InspectMetricsGridProps = {
  controller: InspectController;
};

export function InspectMetricsGrid({ controller }: InspectMetricsGridProps) {
  const { state, metrics } = controller;
  const total = state.summary?.total ?? 0;
  const inspectedCount = state.phase === "inspected" ? total : 0;
  const progressDetail = state.progress ? `${state.progress.processed}/${state.progress.total} · ${state.progress.message}` : `共 ${total} 个 · 处理中`;

  return (
    <section className="metric-grid inspect-metrics">
      <InspectMetric icon={<Inbox />} label="巡检集合" value={total} detail={`认证文件 ${total} 个`} tone="blue" />
      <InspectMetric
        icon={<Activity />}
        label="本次探测"
        value={inspectedCount}
        detail={state.loadingDirectory || state.phase === "inspecting" ? progressDetail : state.phase === "loaded" ? `共 ${total} 个 · 待巡检` : state.summary ? `共 ${total} 个 · 已完成` : "等待加载"}
        tone="cyan"
      />
      <InspectMetric icon={<Trash2 />} label="建议删除" value={metrics.delete} detail={`建议处理 ${metrics.delete} 项`} tone="red" />
      <InspectMetric icon={<Shield />} label="建议禁用" value={metrics.disable} detail={`禁用阈值：${state.threshold}%`} tone="amber" />
      <InspectMetric icon={<Check />} label="建议启用" value={metrics.enable} detail={`保留 ${metrics.keep} 项`} tone="green" />
      <InspectMetric icon={<RotateCcw />} label="需重新登录" value={metrics.relogin} detail="重新登录" tone="purple" />
    </section>
  );
}

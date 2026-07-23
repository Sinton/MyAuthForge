import { ArrowLeftRight, Radar, Scissors, X } from "lucide-react";
import type { TabId } from "../../types";

type RecommendedWorkflowProps = {
  onNavigate: (tab: TabId) => void;
  onDismiss: () => void;
};

export function RecommendedWorkflow({ onNavigate, onDismiss }: RecommendedWorkflowProps) {
  return (
    <section className="recommended-workflow" aria-label="推荐流程">
      <div className="workflow-title">
        <span>推荐流程</span>
        <strong>直接进入业务页面，各任务会在执行前显示来源或账号摘要。</strong>
      </div>
      <div className="workflow-steps">
        <button type="button" onClick={() => onNavigate("convert")}>
          <ArrowLeftRight size={16} />
          <span>账号互转</span>
        </button>
        <button type="button" onClick={() => onNavigate("split")}>
          <Scissors size={16} />
          <span>Sub2API 分片</span>
        </button>
        <button type="button" onClick={() => onNavigate("inspect")}>
          <Radar size={16} />
          <span>Codex 巡检</span>
        </button>
      </div>
      <button type="button" className="workflow-dismiss" onClick={onDismiss} aria-label="关闭推荐流程">
        <X size={15} />
      </button>
    </section>
  );
}

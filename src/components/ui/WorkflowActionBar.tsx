import clsx from "clsx";
import { ArrowRight } from "lucide-react";
import type { WorkflowAction } from "../../types";

type WorkflowActionBarProps = {
  title?: string;
  description?: string;
  actions: WorkflowAction[];
};

export function WorkflowActionBar({ title = "下一步动作", description, actions }: WorkflowActionBarProps) {
  if (actions.length === 0) return null;

  return (
    <section className="workflow-action-bar" aria-label={title}>
      <div className="workflow-action-copy">
        <strong>{title}</strong>
        {description && <span>{description}</span>}
      </div>
      <div className="workflow-action-list">
        {actions.map((action) => (
          <button
            key={action.key}
            type="button"
            className={clsx("workflow-action", action.tone ?? "default")}
            disabled={action.disabled}
            onClick={() => void action.onSelect()}
          >
            {action.icon ?? <ArrowRight size={15} />}
            <span>
              <strong>{action.label}</strong>
              {action.description && <small>{action.description}</small>}
            </span>
          </button>
        ))}
      </div>
    </section>
  );
}

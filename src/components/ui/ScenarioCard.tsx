import clsx from "clsx";
import { CheckCircle2 } from "lucide-react";
import type { ReactNode } from "react";

type ScenarioCardProps = {
  title: string;
  description: string;
  icon?: ReactNode;
  selected?: boolean;
  disabled?: boolean;
  badge?: string;
  meta?: string;
  onClick: () => void;
};

export function ScenarioCard({ title, description, icon, selected = false, disabled = false, badge, meta, onClick }: ScenarioCardProps) {
  return (
    <button type="button" className={clsx("scenario-card", selected && "selected")} disabled={disabled} onClick={onClick}>
      <span className="scenario-icon">{icon ?? <CheckCircle2 size={18} />}</span>
      <span className="scenario-copy">
        <span className="scenario-title-row">
          <strong>{title}</strong>
          {badge && <em>{badge}</em>}
        </span>
        <small>{description}</small>
        {meta && <span className="scenario-meta">{meta}</span>}
      </span>
    </button>
  );
}

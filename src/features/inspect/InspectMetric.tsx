import clsx from "clsx";
import type { ReactNode } from "react";

type InspectMetricProps = {
  icon: ReactNode;
  label: string;
  value: number | string;
  detail: string;
  tone: "blue" | "cyan" | "red" | "amber" | "green" | "purple";
};

export function InspectMetric({ icon, label, value, detail, tone }: InspectMetricProps) {
  return (
    <div className={clsx("inspect-card", tone)}>
      <div className="inspect-card-head">
        <div className="inspect-card-icon">{icon}</div>
        <span>{label}</span>
      </div>
      <strong>{value}</strong>
      <small>{detail}</small>
    </div>
  );
}

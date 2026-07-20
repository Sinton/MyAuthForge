import type { ReactNode } from "react";

type PageIntroProps = {
  eyebrow?: string;
  title: string;
  description: string;
  action?: ReactNode;
};

export function PageIntro({ eyebrow = "任务说明", title, description, action }: PageIntroProps) {
  return (
    <section className="page-intro">
      <div>
        <span>{eyebrow}</span>
        <h2>{title}</h2>
        <p>{description}</p>
      </div>
      {action && <div className="page-intro-action">{action}</div>}
    </section>
  );
}

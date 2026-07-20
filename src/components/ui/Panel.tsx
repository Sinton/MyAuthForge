import type { ReactNode } from "react";

type PanelProps = {
  title: string;
  icon: ReactNode;
  children: ReactNode;
  className?: string;
};

export function Panel({ title, icon, children, className }: PanelProps) {
  return (
    <section className={className ? `tool-panel ${className}` : "tool-panel"}>
      <div className="panel-title">
        {icon}
        <h2>{title}</h2>
      </div>
      {children}
    </section>
  );
}

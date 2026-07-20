import type { ReactNode } from "react";

type IconButtonProps = {
  label: string;
  icon: ReactNode;
  onClick: () => void;
};

export function IconButton({ label, icon, onClick }: IconButtonProps) {
  return (
    <button className="icon-button" onClick={onClick} title={label} aria-label={label}>
      {icon}
    </button>
  );
}


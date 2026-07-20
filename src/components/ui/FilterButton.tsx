import clsx from "clsx";

type FilterButtonProps = {
  active: boolean;
  label: string;
  count: number;
  onClick: () => void;
};

export function FilterButton({ active, label, count, onClick }: FilterButtonProps) {
  return (
    <button className={clsx("filter-chip", active && "active")} onClick={onClick}>
      {label}
      <span>{count}</span>
    </button>
  );
}


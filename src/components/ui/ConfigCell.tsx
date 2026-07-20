type ConfigCellProps = {
  label: string;
  value: string | number;
  detail?: string;
};

export function ConfigCell({ label, value, detail }: ConfigCellProps) {
  return (
    <div className="config-cell">
      <span>{label}</span>
      <strong>{value}</strong>
      {detail && <small>{detail}</small>}
    </div>
  );
}


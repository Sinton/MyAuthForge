import { useId } from "react";

type SwitchProps = {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  description?: string;
  disabled?: boolean;
  className?: string;
};

export function Switch({ checked, onChange, label, description, disabled = false, className = "" }: SwitchProps) {
  const descriptionId = useId();

  return (
    <label className={`switch-field${disabled ? " disabled" : ""}${className ? ` ${className}` : ""}`}>
      <input
        className="switch-input"
        type="checkbox"
        role="switch"
        checked={checked}
        disabled={disabled}
        aria-describedby={description ? descriptionId : undefined}
        onChange={(event) => onChange(event.target.checked)}
      />
      <span className="switch-control" aria-hidden="true">
        <span />
      </span>
      <span className="switch-copy">
        <strong>{label}</strong>
        {description && <small id={descriptionId}>{description}</small>}
      </span>
    </label>
  );
}

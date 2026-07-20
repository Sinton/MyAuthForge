import { UploadCloud } from "lucide-react";
import type { ReactNode } from "react";

type FieldProps = {
  label: string;
  value: string;
  onChange: (value: string) => void;
  onBrowse?: () => void;
  browseControl?: ReactNode;
  placeholder?: string;
  description?: string;
  disabled?: boolean;
};

export function Field({ label, value, onChange, onBrowse, browseControl, placeholder, description, disabled = false }: FieldProps) {
  return (
    <label className="field">
      <span>{label}</span>
      <div className="path-row">
        <input value={value} placeholder={placeholder} onChange={(event) => onChange(event.target.value)} disabled={disabled} />
        {browseControl}
        {!browseControl && onBrowse && (
          <button type="button" className="secondary browse" onClick={onBrowse} disabled={disabled}>
            <UploadCloud size={16} />
            选择
          </button>
        )}
      </div>
      {description && <small className="field-description">{description}</small>}
    </label>
  );
}

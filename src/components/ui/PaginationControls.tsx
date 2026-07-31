import { ChevronLeft, ChevronRight } from "lucide-react";
import type { KeyboardEvent } from "react";

type PaginationControlsProps = {
  page: number;
  totalPages: number;
  onPageChange: (page: number) => void;
  disabled?: boolean;
  label?: string;
  compact?: boolean;
  totalItems?: number;
  pageSize?: number;
  pageSizeOptions?: number[];
  onPageSizeChange?: (size: number) => void;
};

export function PaginationControls({
  page,
  totalPages,
  onPageChange,
  disabled = false,
  label = "分页导航",
  compact = false,
  totalItems,
  pageSize,
  pageSizeOptions = [25, 50, 100],
  onPageSizeChange,
}: PaginationControlsProps) {
  const safeTotalPages = Math.max(1, totalPages);
  const safePage = Math.min(Math.max(1, page), safeTotalPages);
  const start = totalItems === undefined || pageSize === undefined || totalItems === 0 ? 0 : (safePage - 1) * pageSize + 1;
  const end = totalItems === undefined || pageSize === undefined ? 0 : Math.min(totalItems, safePage * pageSize);

  const changePage = (nextPage: number) => {
    if (!disabled) onPageChange(Math.min(Math.max(1, nextPage), safeTotalPages));
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (event.target instanceof HTMLSelectElement) return;
    if (event.key === "ArrowLeft" || event.key === "PageUp") {
      event.preventDefault();
      changePage(safePage - 1);
    } else if (event.key === "ArrowRight" || event.key === "PageDown") {
      event.preventDefault();
      changePage(safePage + 1);
    } else if (event.key === "Home") {
      event.preventDefault();
      changePage(1);
    } else if (event.key === "End") {
      event.preventDefault();
      changePage(safeTotalPages);
    }
  };

  if (compact) {
    return (
      <nav className="memory-json-pagination" aria-label={label} onKeyDown={handleKeyDown}>
        <button type="button" onClick={() => changePage(safePage - 1)} disabled={disabled || safePage <= 1} aria-label="上一页">
          <ChevronLeft size={14} />
        </button>
        <span aria-live="polite">{safePage} / {safeTotalPages}</span>
        <button type="button" onClick={() => changePage(safePage + 1)} disabled={disabled || safePage >= safeTotalPages} aria-label="下一页">
          <ChevronRight size={14} />
        </button>
      </nav>
    );
  }

  return (
    <nav className="pagination-bar" aria-label={label} onKeyDown={handleKeyDown}>
      <span>
        显示 {start}-{end} / {totalItems ?? 0}
      </span>
      <div className="pagination-actions">
        {pageSize !== undefined && onPageSizeChange && (
          <label>
            每页
            <select
              aria-label="每页显示数量"
              disabled={disabled}
              value={pageSize}
              onChange={(event) => onPageSizeChange(Number(event.currentTarget.value))}
            >
              {pageSizeOptions.map((size) => <option key={size} value={size}>{size}</option>)}
            </select>
          </label>
        )}
        <button type="button" aria-label="首页" onClick={() => changePage(1)} disabled={disabled || safePage <= 1}>首页</button>
        <button type="button" aria-label="上一页" onClick={() => changePage(safePage - 1)} disabled={disabled || safePage <= 1}>上一页</button>
        <strong aria-live="polite">{safePage} / {safeTotalPages}</strong>
        <button type="button" aria-label="下一页" onClick={() => changePage(safePage + 1)} disabled={disabled || safePage >= safeTotalPages}>下一页</button>
        <button type="button" aria-label="末页" onClick={() => changePage(safeTotalPages)} disabled={disabled || safePage >= safeTotalPages}>末页</button>
      </div>
    </nav>
  );
}

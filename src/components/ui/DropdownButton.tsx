import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import clsx from "clsx";
import { ChevronDown } from "lucide-react";

export type DropdownMenuItem = {
  key: string;
  label: string;
  description?: string;
  icon?: ReactNode;
  tone?: "default" | "danger";
  disabled?: boolean;
  onSelect: () => void | Promise<void>;
};

type DropdownButtonProps = {
  label: string;
  icon?: ReactNode;
  items: DropdownMenuItem[];
  disabled?: boolean;
  variant?: "primary" | "secondary";
  defaultOpen?: boolean;
};

export function DropdownButton({ label, icon, items, disabled = false, variant = "secondary", defaultOpen = false }: DropdownButtonProps) {
  const [open, setOpen] = useState(defaultOpen);
  const [activeIndex, setActiveIndex] = useState(() => firstEnabledIndex(items));
  const rootRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const menuId = useId();
  const triggerId = `${menuId}-trigger`;

  useEffect(() => {
    if (!open) return;

    const handlePointerDown = (event: PointerEvent) => {
      if (!rootRef.current?.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") closeMenu(true);
    };

    document.addEventListener("pointerdown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("pointerdown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [open]);

  useEffect(() => {
    if (open && activeIndex >= 0) itemRefs.current[activeIndex]?.focus();
  }, [activeIndex, open]);

  const openMenu = (preferredIndex = firstEnabledIndex(items)) => {
    if (disabled || preferredIndex < 0) return;
    setActiveIndex(preferredIndex);
    setOpen(true);
  };

  const closeMenu = (restoreFocus = false) => {
    setOpen(false);
    if (restoreFocus) queueMicrotask(() => triggerRef.current?.focus());
  };

  const moveFocus = (direction: 1 | -1) => {
    const enabled = enabledIndexes(items);
    if (enabled.length === 0) return;
    const position = enabled.indexOf(activeIndex);
    const nextPosition = position < 0 ? 0 : (position + direction + enabled.length) % enabled.length;
    setActiveIndex(enabled[nextPosition]);
  };

  return (
    <div className="dropdown-button-wrap" ref={rootRef}>
      <button
        ref={triggerRef}
        id={triggerId}
        type="button"
        className={clsx("dropdown-button", variant)}
        disabled={disabled}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? menuId : undefined}
        onClick={() => (open ? closeMenu() : openMenu())}
        onKeyDown={(event) => {
          if (event.key === "ArrowDown") {
            event.preventDefault();
            openMenu();
          } else if (event.key === "ArrowUp") {
            event.preventDefault();
            openMenu(lastEnabledIndex(items));
          }
        }}
      >
        {icon}
        {label}
        <ChevronDown size={15} className={clsx("dropdown-chevron", open && "open")} />
      </button>
      {open && (
        <div
          className="dropdown-menu"
          id={menuId}
          role="menu"
          aria-labelledby={triggerId}
          onKeyDown={(event) => {
            if (event.key === "ArrowDown" || event.key === "ArrowUp") {
              event.preventDefault();
              moveFocus(event.key === "ArrowDown" ? 1 : -1);
            } else if (event.key === "Home" || event.key === "End") {
              event.preventDefault();
              setActiveIndex(event.key === "Home" ? firstEnabledIndex(items) : lastEnabledIndex(items));
            } else if (event.key === "Tab") {
              closeMenu();
            }
          }}
        >
          {items.map((item, index) => (
            <button
              ref={(element) => {
                itemRefs.current[index] = element;
              }}
              key={item.key}
              type="button"
              role="menuitem"
              tabIndex={index === activeIndex ? 0 : -1}
              className={clsx("dropdown-item", item.tone === "danger" && "danger")}
              disabled={item.disabled}
              onClick={() => {
                if (item.disabled) return;
                closeMenu();
                void item.onSelect();
              }}
            >
              {item.icon && <span className="dropdown-item-icon">{item.icon}</span>}
              <span className="dropdown-item-copy">
                <strong>{item.label}</strong>
                {item.description && <small>{item.description}</small>}
              </span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

function enabledIndexes(items: DropdownMenuItem[]) {
  return items.flatMap((item, index) => (item.disabled ? [] : [index]));
}

function firstEnabledIndex(items: DropdownMenuItem[]) {
  return items.findIndex((item) => !item.disabled);
}

function lastEnabledIndex(items: DropdownMenuItem[]) {
  for (let index = items.length - 1; index >= 0; index -= 1) {
    if (!items[index].disabled) return index;
  }
  return -1;
}

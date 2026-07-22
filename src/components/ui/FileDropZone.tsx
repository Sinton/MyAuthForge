import { getCurrentWebview } from "@tauri-apps/api/webview";
import clsx from "clsx";
import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";

type FileDropZoneProps = {
  title: string;
  description: string;
  icon?: ReactNode;
  actions?: ReactNode;
  disabled?: boolean;
  className?: string;
  onActivate?: () => void;
  onPathsDropped: (paths: string[]) => void;
};

export function FileDropZone({
  title,
  description,
  icon,
  actions,
  disabled = false,
  className,
  onActivate,
  onPathsDropped,
}: FileDropZoneProps) {
  const rootRef = useRef<HTMLDivElement>(null);
  const disabledRef = useRef(disabled);
  const dropHandlerRef = useRef(onPathsDropped);
  const [dragActive, setDragActive] = useState(false);

  useEffect(() => {
    disabledRef.current = disabled;
    if (disabled) setDragActive(false);
  }, [disabled]);

  useEffect(() => {
    dropHandlerRef.current = onPathsDropped;
  }, [onPathsDropped]);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;

    try {
      void getCurrentWebview()
        .onDragDropEvent((event) => {
          if (disposed) return;
          const element = rootRef.current;
          const payload = event.payload;

          if (!element || disabledRef.current || payload.type === "leave") {
            setDragActive(false);
            return;
          }

          const inside = pointInsideElement(element, payload.position);
          if (payload.type === "enter" || payload.type === "over") {
            setDragActive(inside);
            return;
          }

          setDragActive(false);
          if (inside && payload.paths.length > 0) dropHandlerRef.current(payload.paths);
        })
        .then((cleanup) => {
          if (disposed) cleanup();
          else unlisten = cleanup;
        })
        .catch(() => undefined);
    } catch {}

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  return (
    <div ref={rootRef} className={clsx("file-drop-zone", dragActive && "drag-active", disabled && "disabled", className)}>
      <button type="button" className="file-drop-zone-main" onClick={onActivate} disabled={disabled || !onActivate}>
        {icon && <span className="file-drop-zone-icon">{icon}</span>}
        <span className="file-drop-zone-copy">
          <strong>{dragActive ? "松开即可添加来源" : title}</strong>
          <small>{dragActive ? "文件只会添加到当前转换任务" : description}</small>
        </span>
      </button>
      {actions && <div className="file-drop-zone-actions">{actions}</div>}
    </div>
  );
}

function pointInsideElement(element: HTMLElement, position: { x: number; y: number }) {
  const scale = typeof window === "undefined" ? 1 : window.devicePixelRatio || 1;
  const x = position.x / scale;
  const y = position.y / scale;
  const rect = element.getBoundingClientRect();
  return x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom;
}

import { ChevronRight } from "lucide-react";
import { useState, type KeyboardEvent } from "react";
import clsx from "clsx";

type JsonViewerProps = {
  value: unknown;
  label?: string;
  defaultExpandedDepth?: number;
};

export function JsonViewer({ value, label = "JSON 结构化视图", defaultExpandedDepth = 1 }: JsonViewerProps) {
  const handleTreeKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
    const items = Array.from(event.currentTarget.querySelectorAll<HTMLElement>('[role="treeitem"]'))
      .filter((item) => item.offsetParent !== null);
    if (items.length === 0) return;
    event.preventDefault();
    const currentIndex = items.indexOf(event.target as HTMLElement);
    const targetIndex = event.key === "Home"
      ? 0
      : event.key === "End"
        ? items.length - 1
        : event.key === "ArrowDown"
          ? Math.min(items.length - 1, currentIndex < 0 ? 0 : currentIndex + 1)
          : Math.max(0, currentIndex < 0 ? items.length - 1 : currentIndex - 1);
    items[targetIndex]?.focus();
  };

  return (
    <div className="json-viewer" role="tree" tabIndex={0} aria-label={label} onKeyDown={handleTreeKeyDown}>
      <JsonNode value={value} depth={0} defaultExpandedDepth={defaultExpandedDepth} />
    </div>
  );
}

function JsonNode({
  name,
  value,
  depth,
  defaultExpandedDepth,
}: {
  name?: string | number;
  value: unknown;
  depth: number;
  defaultExpandedDepth: number;
}) {
  if (Array.isArray(value)) {
    return (
      <JsonBranch
        name={name}
        entries={value.map((entryValue, index) => [index, entryValue] as const)}
        openToken="["
        closeToken="]"
        depth={depth}
        defaultExpandedDepth={defaultExpandedDepth}
      />
    );
  }
  if (value !== null && typeof value === "object") {
    return (
      <JsonBranch
        name={name}
        entries={Object.entries(value as Record<string, unknown>)}
        openToken="{"
        closeToken="}"
        depth={depth}
        defaultExpandedDepth={defaultExpandedDepth}
      />
    );
  }

  return (
    <div className="json-line" role="treeitem" aria-level={depth + 1} tabIndex={-1}>
      <JsonKey name={name} />
      <JsonPrimitive value={value} />
    </div>
  );
}

function JsonBranch({
  name,
  entries,
  openToken,
  closeToken,
  depth,
  defaultExpandedDepth,
}: {
  name?: string | number;
  entries: ReadonlyArray<readonly [string | number, unknown]>;
  openToken: "{" | "[";
  closeToken: "}" | "]";
  depth: number;
  defaultExpandedDepth: number;
}) {
  const [open, setOpen] = useState(depth < defaultExpandedDepth);
  if (entries.length === 0) {
    return (
      <div className="json-line" role="treeitem" aria-level={depth + 1} tabIndex={-1}>
        <JsonKey name={name} />
        <span className="json-bracket">{openToken}{closeToken}</span>
      </div>
    );
  }

  const handleKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (event.key === "ArrowRight") {
      event.preventDefault();
      if (!open) setOpen(true);
      else event.currentTarget.parentElement?.querySelector<HTMLElement>('[role="group"] [role="treeitem"]')?.focus();
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      if (open) {
        setOpen(false);
      } else {
        event.currentTarget.parentElement?.parentElement
          ?.closest(".json-branch")
          ?.querySelector<HTMLElement>(":scope > .json-toggle")
          ?.focus();
      }
    }
  };

  return (
    <div className="json-branch">
      <button
        type="button"
        className="json-toggle"
        role="treeitem"
        aria-level={depth + 1}
        aria-expanded={open}
        tabIndex={-1}
        onClick={() => setOpen((value) => !value)}
        onKeyDown={handleKeyDown}
      >
        <ChevronRight size={12} className={clsx(open && "open")} />
        <JsonKey name={name} />
        <span className="json-bracket">{openToken}</span>
        {!open && <span className="json-summary">{entries.length} 项 {closeToken}</span>}
      </button>
      {open && (
        <div className="json-children" role="group">
          {entries.map(([entryName, entryValue]) => (
            <JsonNode
              key={entryName}
              name={entryName}
              value={entryValue}
              depth={depth + 1}
              defaultExpandedDepth={defaultExpandedDepth}
            />
          ))}
          <div className="json-line json-close" aria-hidden="true">
            <span className="json-bracket">{closeToken}</span>
          </div>
        </div>
      )}
    </div>
  );
}

function JsonKey({ name }: { name?: string | number }) {
  if (name === undefined) return null;
  return <span className="json-key">{typeof name === "number" ? name : `"${name}"`}: </span>;
}

function JsonPrimitive({ value }: { value: unknown }) {
  if (value === null) return <span className="json-null">null</span>;
  if (typeof value === "number") return <span className="json-number">{value}</span>;
  if (typeof value === "boolean") return <span className="json-boolean">{String(value)}</span>;
  return <span className="json-string">{JSON.stringify(String(value))}</span>;
}

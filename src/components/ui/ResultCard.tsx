import { useState } from "react";
import { ChevronRight, FileJson } from "lucide-react";
import { JsonViewer } from "./JsonViewer";

type ResultCardProps = {
  result: unknown;
  title?: string;
};

export function ResultCard({ result, title = "查看原始 JSON" }: ResultCardProps) {
  const [expanded, setExpanded] = useState(false);

  return (
    <details className="result raw-result" onToggle={(event) => setExpanded(event.currentTarget.open)}>
      <summary>
        <ChevronRight size={14} />
        <FileJson size={15} />
        {title}
      </summary>
      {expanded && <JsonViewer value={result} label={title} />}
    </details>
  );
}

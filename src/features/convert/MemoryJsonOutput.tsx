import { ChevronLeft, ChevronRight, Clipboard, FileJson } from "lucide-react";
import { useEffect, useState } from "react";
import { ResultCard } from "../../components/ui";
import type { NamedJsonContent } from "../../types";

const DEFAULT_PAGE_SIZE = 20;

export function MemoryJsonOutput({ files, title = "页面 JSON" }: { files: NamedJsonContent[]; title?: string }) {
  const [page, setPage] = useState(1);
  const totalPages = Math.max(1, Math.ceil(files.length / DEFAULT_PAGE_SIZE));
  const safePage = Math.min(page, totalPages);
  const visibleFiles = files.slice((safePage - 1) * DEFAULT_PAGE_SIZE, safePage * DEFAULT_PAGE_SIZE);

  useEffect(() => {
    setPage(1);
  }, [files]);

  if (files.length === 0) return null;

  return (
    <section className="memory-json-output">
      <header>
        <div>
          <strong>{title}</strong>
          <small>{files.length === 1 ? "已在内存生成，可查看或复制。" : `共 ${files.length} 份独立 JSON，每页 ${DEFAULT_PAGE_SIZE} 条。`}</small>
        </div>
        {totalPages > 1 && (
          <div className="memory-json-pagination">
            <button type="button" onClick={() => setPage((value) => Math.max(1, value - 1))} disabled={safePage <= 1} aria-label="上一页">
              <ChevronLeft size={14} />
            </button>
            <span>{safePage} / {totalPages}</span>
            <button type="button" onClick={() => setPage((value) => Math.min(totalPages, value + 1))} disabled={safePage >= totalPages} aria-label="下一页">
              <ChevronRight size={14} />
            </button>
          </div>
        )}
      </header>
      <div className="memory-json-list">
        {visibleFiles.map((file, index) => (
          <MemoryJsonItem file={file} key={`${file.name}-${(safePage - 1) * DEFAULT_PAGE_SIZE + index}`} />
        ))}
      </div>
    </section>
  );
}

function MemoryJsonItem({ file }: { file: NamedJsonContent }) {
  const [copied, setCopied] = useState(false);
  const parsed = parseJson(file.content);

  const copy = async () => {
    if (typeof navigator === "undefined" || !navigator.clipboard) return;
    try {
      await navigator.clipboard.writeText(file.content);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1200);
    } catch {
      setCopied(false);
    }
  };

  return (
    <article className="memory-json-item">
      <div className="memory-json-item-head">
        <span><FileJson size={15} /></span>
        <strong>{file.name}</strong>
        <button type="button" className="secondary compact" onClick={copy}>
          <Clipboard size={14} />
          {copied ? "已复制" : "复制"}
        </button>
      </div>
      <ResultCard result={parsed} title="展开 JSON 文本" />
    </article>
  );
}

function parseJson(content: string) {
  try {
    return JSON.parse(content) as unknown;
  } catch {
    return content;
  }
}

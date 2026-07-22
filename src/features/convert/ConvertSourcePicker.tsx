import { AlertTriangle, FileJson, FolderOpen, Trash2, UploadCloud, X } from "lucide-react";
import { FileDropZone } from "../../components/ui";

export type ConvertMode = "toSub2api" | "toCpa";
export type ConvertSourceMode = "path" | "inline";
export type ConvertSourceKind = "file" | "directory" | "unknown";

export type ConvertSourceItem = {
  path: string;
  kind: ConvertSourceKind;
};

type ConvertSourcePickerProps = {
  mode: ConvertMode;
  sourceMode: ConvertSourceMode;
  sources: ConvertSourceItem[];
  jsonContent: string;
  recursive: boolean;
  busy: boolean;
  issue?: string;
  onSourceModeChange: (mode: ConvertSourceMode) => void;
  onPickFiles: () => void;
  onPickDirectory: () => void;
  onPathsDropped: (paths: string[]) => void;
  onRemoveSource: (path: string) => void;
  onClearSources: () => void;
  onJsonContentChange: (value: string) => void;
  onRecursiveChange: (value: boolean) => void;
};

const VISIBLE_SOURCE_LIMIT = 6;

export function ConvertSourcePicker({
  mode,
  sourceMode,
  sources,
  jsonContent,
  recursive,
  busy,
  issue,
  onSourceModeChange,
  onPickFiles,
  onPickDirectory,
  onPathsDropped,
  onRemoveSource,
  onClearSources,
  onJsonContentChange,
  onRecursiveChange,
}: ConvertSourcePickerProps) {
  const isForward = mode === "toSub2api";
  const visibleSources = sources.slice(0, VISIBLE_SOURCE_LIMIT);
  const hiddenCount = Math.max(0, sources.length - visibleSources.length);
  const fileTabLabel = sources.length > 0 ? `选择文件 · ${sources.length}` : "选择文件";

  return (
    <div className="convert-source-picker">
      <div className="convert-source-mode" aria-label="来源输入方式">
        <button type="button" className={sourceMode === "path" ? "selected" : ""} onClick={() => onSourceModeChange("path")} disabled={busy}>
          <UploadCloud size={15} />
          {fileTabLabel}
        </button>
        <button type="button" className={sourceMode === "inline" ? "selected" : ""} onClick={() => onSourceModeChange("inline")} disabled={busy}>
          <FileJson size={15} />
          粘贴 JSON
        </button>
      </div>

      {sourceMode === "path" ? (
        <>
          <FileDropZone
            title={isForward ? "拖入 CPA/Token JSON 或认证目录" : "拖入一个 Sub2API JSON"}
            description={isForward ? "支持多选 JSON，也可以直接拖入整个目录" : "仅接受一个包含 accounts 的 Sub2API JSON 文件"}
            icon={<UploadCloud size={24} />}
            disabled={busy}
            onActivate={onPickFiles}
            onPathsDropped={onPathsDropped}
            actions={
              <>
                <button type="button" className="secondary compact" onClick={onPickFiles} disabled={busy}>
                  <FileJson size={15} />
                  {isForward ? "选择 JSON 文件" : "选择 Sub2API JSON"}
                </button>
                {isForward && (
                  <button type="button" className="secondary compact" onClick={onPickDirectory} disabled={busy}>
                    <FolderOpen size={15} />
                    选择文件夹
                  </button>
                )}
              </>
            }
          />

          {sources.length > 0 && (
            <section className="convert-source-selection" aria-label="已选择来源">
              <header>
                <div>
                  <strong>已选择 {sources.length} 个来源</strong>
                  <small>{isForward ? "转换时会合并处理，重复路径已自动忽略。" : "反向转换只处理这一份 Sub2API 文件。"}</small>
                </div>
                <button type="button" className="source-clear-button" onClick={onClearSources} disabled={busy}>
                  <Trash2 size={14} />
                  清空
                </button>
              </header>
              <div className="convert-source-list" role="list">
                {visibleSources.map((source) => (
                  <div className="convert-source-row" role="listitem" key={source.path} title={source.path}>
                    <span className={`convert-source-kind ${source.kind}`}>{sourceKindLabel(source.kind)}</span>
                    <span className="convert-source-path">
                      <strong>{sourceName(source.path)}</strong>
                      <small>{source.path}</small>
                    </span>
                    <button type="button" className="source-remove-button" onClick={() => onRemoveSource(source.path)} disabled={busy} aria-label={`移除 ${sourceName(source.path)}`}>
                      <X size={14} />
                    </button>
                  </div>
                ))}
              </div>
              {hiddenCount > 0 && <div className="convert-source-more">另有 {hiddenCount} 个来源已收起，转换时仍会全部处理。</div>}
            </section>
          )}

          {isForward && (
            <div className="options convert-recursive-option">
              <label>
                <input type="checkbox" checked={recursive} onChange={(event) => onRecursiveChange(event.target.checked)} disabled={busy} />
                递归扫描目录
              </label>
              <span className="muted-option">只对选中的目录生效，单个 JSON 文件不受影响。</span>
            </div>
          )}
        </>
      ) : (
        <label className="field convert-inline-source-field">
          <span>{isForward ? "粘贴 CPA/Token JSON" : "粘贴 Sub2API JSON"}</span>
          <textarea
            value={jsonContent}
            onChange={(event) => onJsonContentChange(event.target.value)}
            placeholder={isForward ? "粘贴一个 CPA/Token 认证 JSON…" : "粘贴包含 accounts 数组的 Sub2API JSON…"}
            disabled={busy}
            spellCheck={false}
          />
          <small className="field-description">只会提交当前可见的粘贴内容，已选择的文件不会同时处理。</small>
        </label>
      )}

      {issue && (
        <div className="source-alert error convert-source-issue">
          <AlertTriangle size={16} />
          {issue}
        </div>
      )}
    </div>
  );
}

function sourceKindLabel(kind: ConvertSourceKind) {
  if (kind === "directory") return "目录";
  if (kind === "file") return "JSON";
  return "路径";
}

function sourceName(path: string) {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] || path;
}

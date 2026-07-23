import { Braces, FileJson, Files, FolderTree, Save } from "lucide-react";
import type { ReactNode } from "react";
import { Field } from "../../components/ui";
import type { ForwardOutputMode, ReverseOutputMode } from "../../types";
import type { ConvertMode } from "./ConvertSourcePicker";

type ConvertOutputSettingsProps = {
  mode: ConvertMode;
  forwardMode: ForwardOutputMode;
  reverseMode: ReverseOutputMode;
  outputPath: string;
  outputDir: string;
  chunkSize: number;
  reverseBatchSize: number;
  busy: boolean;
  issue?: string;
  onForwardModeChange: (mode: ForwardOutputMode) => void;
  onReverseModeChange: (mode: ReverseOutputMode) => void;
  onOutputPathChange: (value: string) => void;
  onOutputDirChange: (value: string) => void;
  onChunkSizeChange: (value: number) => void;
  onReverseBatchSizeChange: (value: number) => void;
  onPickOutput: () => void;
};

export function ConvertOutputSettings({
  mode,
  forwardMode,
  reverseMode,
  outputPath,
  outputDir,
  chunkSize,
  reverseBatchSize,
  busy,
  issue,
  onForwardModeChange,
  onReverseModeChange,
  onOutputPathChange,
  onOutputDirChange,
  onChunkSizeChange,
  onReverseBatchSizeChange,
  onPickOutput,
}: ConvertOutputSettingsProps) {
  const isForward = mode === "toSub2api";

  return (
    <div className="convert-output-settings">
      <div className="output-mode-grid" aria-label="输出方式">
        {isForward ? (
          <>
            <OutputModeCard
              title="页面 JSON"
              description="不写入磁盘，可直接查看和复制"
              icon={<Braces size={17} />}
              selected={forwardMode === "text"}
              disabled={busy}
              onClick={() => onForwardModeChange("text")}
            />
            <OutputModeCard
              title="单个 JSON 文件"
              description="全部账号写入一个 Sub2API 文件"
              icon={<FileJson size={17} />}
              selected={forwardMode === "single_file"}
              disabled={busy}
              onClick={() => onForwardModeChange("single_file")}
            />
            <OutputModeCard
              title="分片 JSON 文件"
              description="按账号数量生成多个 part 文件"
              icon={<Files size={17} />}
              selected={forwardMode === "chunked_files"}
              disabled={busy}
              onClick={() => onForwardModeChange("chunked_files")}
            />
          </>
        ) : (
          <>
            <OutputModeCard
              title="页面 JSON"
              description="按账号展示独立 CPA JSON"
              icon={<Braces size={17} />}
              selected={reverseMode === "text"}
              disabled={busy}
              onClick={() => onReverseModeChange("text")}
            />
            <OutputModeCard
              title="单账号文件"
              description="一个账号一个 JSON，平铺到目录"
              icon={<FileJson size={17} />}
              selected={reverseMode === "per_account_files"}
              disabled={busy}
              onClick={() => onReverseModeChange("per_account_files")}
            />
            <OutputModeCard
              title="批次目录"
              description="一个账号一个 JSON，按目录分组"
              icon={<FolderTree size={17} />}
              selected={reverseMode === "batched_directories"}
              disabled={busy}
              onClick={() => onReverseModeChange("batched_directories")}
            />
          </>
        )}
      </div>

      {isForward && forwardMode === "text" && <OutputModeNotice>结果在页面内生成，最多支持 1000 个账号，不会写入任何文件。</OutputModeNotice>}
      {!isForward && reverseMode === "text" && <OutputModeNotice>每个账号生成一份独立 CPA JSON，可分页查看和逐个复制，最多支持 1000 个账号。</OutputModeNotice>}

      {isForward && forwardMode !== "text" && (
        <div className="output-mode-config">
          <Field
            label={forwardMode === "single_file" ? "Sub2API 输出文件" : "分片文件位置"}
            value={outputPath}
            onChange={onOutputPathChange}
            disabled={busy}
            placeholder="请选择 JSON 文件保存位置"
            browseControl={
              <button type="button" className="secondary browse" onClick={onPickOutput} disabled={busy}>
                <Save size={16} />
                选择
              </button>
            }
            description={
              forwardMode === "single_file"
                ? "只生成一个完整 Sub2API JSON；超过 300 个账号时执行前会再次确认。"
                : `${splitExample(outputPath)}；不会额外生成完整主文件。`
            }
          />
          {forwardMode === "chunked_files" && (
            <label className="field small output-count-field">
              <span>每片账号数</span>
              <input type="number" min={1} max={300} value={chunkSize} onChange={(event) => onChunkSizeChange(Number(event.target.value))} disabled={busy} />
              <small className="field-description">范围 1-300，默认 300。</small>
            </label>
          )}
        </div>
      )}

      {!isForward && reverseMode !== "text" && (
        <div className="output-mode-config">
          <Field
            label="CPA/Token 输出目录"
            value={outputDir}
            onChange={onOutputDirChange}
            disabled={busy}
            placeholder="请选择输出目录"
            browseControl={
              <button type="button" className="secondary browse" onClick={onPickOutput} disabled={busy}>
                <Save size={16} />
                选择
              </button>
            }
            description={reverseMode === "per_account_files" ? "一个账号一个 JSON，直接写入所选目录。" : "一个账号一个 JSON，并写入 batch-001、batch-002 等批次目录。"}
          />
          {reverseMode === "batched_directories" && (
            <label className="field small output-count-field">
              <span>每批账号数</span>
              <input
                type="number"
                min={1}
                max={5000}
                value={reverseBatchSize}
                onChange={(event) => onReverseBatchSizeChange(Number(event.target.value))}
                disabled={busy}
              />
              <small className="field-description">默认 300，范围 1-5000。</small>
            </label>
          )}
        </div>
      )}

      {issue && <div className="output-mode-issue">{issue}</div>}
    </div>
  );
}

function OutputModeCard({
  title,
  description,
  icon,
  selected,
  disabled,
  onClick,
}: {
  title: string;
  description: string;
  icon: ReactNode;
  selected: boolean;
  disabled: boolean;
  onClick: () => void;
}) {
  return (
    <button type="button" className={`output-mode-card${selected ? " selected" : ""}`} onClick={onClick} disabled={disabled} aria-pressed={selected}>
      <span>{icon}</span>
      <strong>{title}</strong>
      <small>{description}</small>
    </button>
  );
}

function OutputModeNotice({ children }: { children: ReactNode }) {
  return (
    <div className="output-mode-notice">
      <Braces size={15} />
      {children}
    </div>
  );
}

function splitExample(path: string) {
  if (!path.trim()) return "选择一次保存位置后，将生成 name-part01.json";
  const name = path.split(/[\\/]/).pop()?.replace(/\.json$/i, "") || "sub2api-output";
  return `将生成 ${name}-part01.json、${name}-part02.json 等文件`;
}

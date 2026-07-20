import { useEffect, useMemo, useRef, useState } from "react";
import { AlertTriangle, ArrowLeftRight, Clipboard, Eye, Play, RotateCcw, Scissors } from "lucide-react";
import { selectJsonFile } from "../../api/dialog";
import { checkOutputConflicts, previewSub2api, splitSub2api } from "../../api/tauri";
import { Field, OverwriteConfirmDialog, Panel, TaskResultCard, TaskRunningBanner, WorkflowActionBar } from "../../components/ui";
import { MAX_CHUNK_SIZE } from "../../lib/constants";
import { createSharedSource, detectJsonKindFromContent, detectJsonKindFromPath } from "../../lib/workflow";
import type { OutputConflictSummary, RunTask, SharedSourceSetter, SharedSourceState, SplitRequest, SplitSummary, Sub2apiPreviewSummary, TaskFileItem, TaskIssue, WorkflowNavigate } from "../../types";

export type SourceMode = "path" | "inline";

type SplitPanelProps = {
  busy: boolean;
  runTask: RunTask;
  sharedSource?: SharedSourceState | null;
  onSharedSourceChange: SharedSourceSetter;
  onNavigate: WorkflowNavigate;
};

export function SplitPanel({ busy, runTask, sharedSource, onSharedSourceChange, onNavigate }: SplitPanelProps) {
  const [sourceMode, setSourceMode] = useState<SourceMode>("path");
  const [inputPath, setInputPath] = useState("");
  const [jsonContent, setJsonContent] = useState("");
  const [prefix, setPrefix] = useState("");
  const [chunkSize, setChunkSize] = useState(MAX_CHUNK_SIZE);
  const [preview, setPreview] = useState<Sub2apiPreviewSummary | null>(null);
  const [summary, setSummary] = useState<SplitSummary | null>(null);
  const [errorMessage, setErrorMessage] = useState("");
  const [overwriteSummary, setOverwriteSummary] = useState<OutputConflictSummary | null>(null);
  const prefixEditedRef = useRef(false);

  const hasPath = inputPath.trim().length > 0;
  const hasInline = jsonContent.trim().length > 0;
  const sourceReady = sourceMode === "path" ? hasPath : hasInline;
  const detectedKind = sourceMode === "inline" ? detectJsonKindFromContent(jsonContent) : detectJsonKindFromPath(inputPath);
  const validationIssue = useMemo(() => validateChunkSize(chunkSize), [chunkSize]);
  const canExecute = sourceReady && !validationIssue;
  const sourceNotice = useMemo(() => {
    if (sourceMode === "path" && hasInline) return "当前选择“文件来源”，粘贴 JSON 会被忽略。";
    if (sourceMode === "inline" && hasPath) return "当前选择“粘贴 JSON”，文件路径会被忽略。";
    return "";
  }, [hasInline, hasPath, sourceMode]);

  const applyPathSource = (value: string) => {
    setInputPath(value);
    if (!prefixEditedRef.current) setPrefix(deriveSplitOutputPrefix(value));
  };

  useEffect(() => {
    if (!sharedSource?.sourcePath) return;
    applyPathSource(sharedSource.sourcePath);
    setSourceMode("path");
  }, [sharedSource?.updatedAtMs]);

  const pickFile = async () => {
    const selected = await selectJsonFile();
    if (selected) {
      applyPathSource(selected);
      setSourceMode("path");
      onSharedSourceChange(createSharedSource({ sourcePath: selected, origin: "split", sourceKind: "file", detectedKind: "sub2api" }));
    }
  };

  const updateInputPath = (value: string) => {
    applyPathSource(value);
    if (value.trim()) onSharedSourceChange(createSharedSource({ sourcePath: value, origin: "split", sourceKind: "file", detectedKind: detectJsonKindFromPath(value) }));
  };

  const updatePrefix = (value: string) => {
    prefixEditedRef.current = true;
    setPrefix(value);
  };

  const refreshPreview = async () => {
    if (!sourceReady || busy) return;
    setErrorMessage("");
    try {
      const result = await runTask(
        "Sub2API 分片预览",
        () =>
          previewSub2api({
            input_path: sourceMode === "path" ? inputPath : null,
            json_content: sourceMode === "inline" ? jsonContent : null,
            chunk_size: chunkSize,
            output_prefix: prefix.trim() || null,
          }),
        "split",
      );
      if (result) setPreview(result);
    } catch (error) {
      setErrorMessage(error instanceof Error ? error.message : String(error));
    }
  };

  const buildSplitRequest = (overwriteExisting = false): SplitRequest => ({
    input_path: sourceMode === "path" ? inputPath : null,
    json_content: sourceMode === "inline" ? jsonContent : null,
    chunk_size: chunkSize,
    output_prefix: prefix.trim() || null,
    overwrite_existing: overwriteExisting,
  });

  const runSplit = async (overwriteExisting = false) => {
    setErrorMessage("");
    try {
      const result = await runTask("Sub2API 分片", () => splitSub2api(buildSplitRequest(overwriteExisting)), "split");
      if (result) {
        setSummary(result);
        const firstOutput = result.part_files[0];
        if (firstOutput) onSharedSourceChange(createSharedSource({ sourcePath: firstOutput, origin: "split", sourceKind: "file", detectedKind: "sub2api" }));
      }
    } catch (error) {
      setErrorMessage(error instanceof Error ? error.message : String(error));
    }
  };

  const prepareExecute = async () => {
    if (!canExecute || busy) return;
    setErrorMessage("");
    try {
      const conflictSummary = await runTask("输出覆盖预检", () => checkOutputConflicts({ task: "split_sub2api", split: buildSplitRequest(false) }), "split");
      if (conflictSummary?.conflicts.length) {
        setOverwriteSummary(conflictSummary);
        return;
      }
      await runSplit(false);
    } catch (error) {
      setErrorMessage(error instanceof Error ? error.message : String(error));
    }
  };

  return (
    <Panel title="超大 Sub2API JSON 分片" icon={<Scissors />} className="split-tool-panel">
      <p className="split-page-summary">选择一个 Sub2API 来源，确认预计分片数量后再写入；目标文件冲突会先提示确认。</p>
      {busy && <TaskRunningBanner message="正在处理分片任务" detail="预览只读取来源，确认分片前会检查输出路径冲突。" />}
      {errorMessage && (
        <TaskResultCard
          title="任务执行失败"
          conclusion={{ tone: "error", title: "本次分片没有完成", description: errorMessage }}
          emptyText="请调整 Sub2API 来源、分片数量或输出前缀后重试。"
        />
      )}
      <div className="split-task-sheet">
        <section className="split-task-section">
          <StepHead index={1} title="选择 Sub2API 来源" description="本次分片只处理一个来源：文件路径或粘贴 JSON。" />
          <div className="split-source-toolbar">
            <span className="split-source-toolbar-label">来源类型</span>
            <div className="mode-switch split-source-mode-switch" aria-label="分片来源类型">
              <button className={sourceMode === "path" ? "selected" : ""} onClick={() => setSourceMode("path")} disabled={busy}>
                文件
              </button>
              <button className={sourceMode === "inline" ? "selected" : ""} onClick={() => setSourceMode("inline")} disabled={busy}>
                粘贴 JSON
              </button>
            </div>
            <span className="task-hint">{sourceMode === "path" ? "从磁盘读取 Sub2API JSON。" : "只使用粘贴内容，不读取文件路径。"}</span>
          </div>

          <SplitSourceInput
            sourceMode={sourceMode}
            inputPath={inputPath}
            jsonContent={jsonContent}
            busy={busy}
            onInputPathChange={updateInputPath}
            onJsonContentChange={setJsonContent}
            onBrowse={pickFile}
          />

          {detectedKind !== "unknown" && (
            <div className={detectedKind === "sub2api" ? "source-alert success" : "source-alert"}>
              <Eye size={16} />
              当前来源识别为 {detectedKind === "sub2api" ? "Sub2API 候选，可直接预览分片。" : "非典型 Sub2API 文件，请先预览确认。"}
            </div>
          )}

          {sourceNotice && (
            <div className="source-alert">
              <AlertTriangle size={16} />
              {sourceNotice}
            </div>
          )}
        </section>

        <section className="split-task-section">
          <StepHead index={2} title="分片设置与预览" description="先估算账号总数和分片数量，确认无误后再写入文件。" />
          <div className="grid two">
            <Field
              label="输出文件前缀"
              value={prefix}
              onChange={updatePrefix}
              placeholder="选择文件后自动生成"
              disabled={busy}
              description="选择来源后自动生成，可按需修改；留空时仅生成可复制的内存分片。"
            />
            <label className="field small">
              <span>每片账号数</span>
              <input
                type="number"
                min={1}
                max={MAX_CHUNK_SIZE}
                value={chunkSize}
                onChange={(event) => setChunkSize(Number(event.target.value))}
                disabled={busy}
              />
              <small className="field-description">推荐值 {MAX_CHUNK_SIZE}，可修改；范围 1-{MAX_CHUNK_SIZE}。</small>
            </label>
          </div>

          {validationIssue && (
            <div className="source-alert error">
              <AlertTriangle size={16} />
              {validationIssue}
            </div>
          )}

          <div className="task-action-row">
            <span className="task-hint">{sourceReady ? "来源已就绪，可生成分片预览。" : "请先选择文件或粘贴 Sub2API JSON。"}</span>
            <button className="secondary" onClick={refreshPreview} disabled={!sourceReady || busy}>
              <Eye size={17} />
              生成预览
            </button>
          </div>

        </section>
      </div>

      {preview && <PreviewCard preview={preview} validationIssue={validationIssue} canExecute={canExecute} busy={busy} onExecute={prepareExecute} />}
      {summary && <SplitResult summary={summary} onNavigate={onNavigate} />}
      <OverwriteConfirmDialog summary={overwriteSummary} busy={busy} onCancel={() => setOverwriteSummary(null)} onConfirm={() => {
        setOverwriteSummary(null);
        void runSplit(true);
      }} />
    </Panel>
  );
}

export function SplitSourceInput({
  sourceMode,
  inputPath,
  jsonContent,
  busy,
  onInputPathChange,
  onJsonContentChange,
  onBrowse,
}: {
  sourceMode: SourceMode;
  inputPath: string;
  jsonContent: string;
  busy: boolean;
  onInputPathChange: (value: string) => void;
  onJsonContentChange: (value: string) => void;
  onBrowse: () => void;
}) {
  if (sourceMode === "inline") {
    return (
      <label className="field split-inline-source-field">
        <span>粘贴 Sub2API JSON 内容</span>
        <textarea value={jsonContent} onChange={(event) => onJsonContentChange(event.target.value)} placeholder='{"accounts":[...]}' disabled={busy} />
        <small className="field-description">适合临时处理剪贴板内容；切回文件模式时不会读取这里的 JSON。</small>
      </label>
    );
  }

  return (
    <Field
      label="Sub2API JSON 文件"
      value={inputPath}
      onChange={onInputPathChange}
      onBrowse={onBrowse}
      placeholder="请选择或粘贴 Sub2API JSON 文件路径"
      disabled={busy}
      description="从磁盘读取单个 Sub2API JSON 文件；选择文件后会自动带出输出前缀。"
    />
  );
}

function StepHead({ index, title, description }: { index: number; title: string; description: string }) {
  return (
    <div className="task-step-head">
      <span className="task-step-index">{index}</span>
      <div>
        <h3>{title}</h3>
        <p>{description}</p>
      </div>
    </div>
  );
}

function PreviewCard({
  preview,
  validationIssue,
  canExecute,
  busy,
  onExecute,
}: {
  preview: Sub2apiPreviewSummary;
  validationIssue: string;
  canExecute: boolean;
  busy: boolean;
  onExecute: () => void;
}) {
  return (
    <TaskResultCard
      title="分片预览"
      description={preview.source === "inline" ? "来源：粘贴 JSON" : "来源：文件"}
      metrics={[
        { label: "账号总数", value: preview.accounts, tone: "blue" },
        { label: "每片账号", value: preview.chunk_size, tone: "muted" },
        { label: "预计分片", value: preview.estimated_parts, tone: preview.estimated_parts ? "green" : "amber" },
      ]}
      issues={previewIssues(preview, validationIssue)}
      raw={preview}
    >
      <WorkflowActionBar
        title="确认执行"
        description="预览无误后直接开始写入分片文件。"
        actions={[
          {
            key: "execute",
            label: "确认分片",
            description: canExecute ? "按当前预览执行" : "请先修正错误",
            icon: <Play size={15} />,
            tone: "primary",
            disabled: busy || !canExecute || preview.issues.some((issue) => issue.includes("失败") || issue.includes("缺少")),
            onSelect: onExecute,
          },
        ]}
      />
    </TaskResultCard>
  );
}

function SplitResult({ summary, onNavigate }: { summary: SplitSummary; onNavigate: WorkflowNavigate }) {
  return (
    <TaskResultCard
      title="Sub2API 分片结果"
      description="已按指定数量拆分账号，文件清单可直接复制路径。"
      conclusion={{
        tone: summary.part_files.length || summary.part_texts.length ? "success" : "warning",
        title: `已生成 ${summary.part_files.length + summary.part_texts.length} 个分片`,
        description: summary.part_files.length ? "分片文件已写入磁盘，可复制路径继续使用。" : "未写入磁盘，仅生成可复制的内存分片。",
      }}
      metrics={[
        { label: "账号总数", value: summary.accounts, tone: "blue" },
        { label: "每片账号", value: summary.chunk_size, tone: "muted" },
        { label: "生成分片", value: summary.part_files.length + summary.part_texts.length, tone: "green" },
      ]}
      files={splitFiles(summary)}
      raw={summary}
    >
      <WorkflowActionBar
        title="下一步动作"
        description="分片完成后可以复制路径，或回到互转继续处理。"
        actions={[
          {
            key: "copy-all",
            label: "复制全部路径",
            description: `${summary.part_files.length} 个磁盘文件`,
            icon: <Clipboard size={15} />,
            disabled: summary.part_files.length === 0,
            onSelect: () => copyText(summary.part_files.join("\n")),
          },
          {
            key: "convert",
            label: "返回互转",
            description: "继续处理账号 JSON",
            icon: <ArrowLeftRight size={15} />,
            onSelect: () => onNavigate("convert"),
          },
          {
            key: "scan",
            label: "返回预检",
            description: "检查来源目录",
            icon: <RotateCcw size={15} />,
            onSelect: () => onNavigate("scan"),
          },
        ]}
      />
    </TaskResultCard>
  );
}

function splitFiles(summary: SplitSummary): TaskFileItem[] {
  return [
    ...summary.part_files.map((path) => ({ path })),
    ...summary.part_texts.map((file) => ({ name: file.name, content: file.content })),
  ];
}

function previewIssues(preview: Sub2apiPreviewSummary, validationIssue: string): TaskIssue[] {
  const issues = preview.issues.map((message) => ({ message, tone: message.includes("失败") || message.includes("缺少") ? "error" : "warning" }) satisfies TaskIssue);
  if (validationIssue) issues.unshift({ message: validationIssue, tone: "error" });
  return issues;
}

function validateChunkSize(value: number) {
  if (!Number.isFinite(value) || value <= 0) return "每片账号数必须大于 0。";
  if (value > MAX_CHUNK_SIZE) return `每片账号数不能超过 ${MAX_CHUNK_SIZE}。`;
  return "";
}

export function deriveSplitOutputPrefix(inputPath: string) {
  return inputPath.trim().replace(/\.json$/i, "");
}

async function copyText(value: string) {
  if (!value || typeof navigator === "undefined" || !navigator.clipboard) return;
  await navigator.clipboard.writeText(value);
}

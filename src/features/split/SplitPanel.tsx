import { AlertTriangle, Eye, Scissors } from "lucide-react";
import {
  Field,
  OverwriteConfirmDialog,
  Panel,
  TaskProgressCard,
  TaskRecoveryCard,
  TaskResultCard,
  TaskRunningBanner,
} from "../../components/ui";
import { MAX_CHUNK_SIZE } from "../../lib/constants";
import { latestCompletedTask } from "../../lib/tasks";
import type {
  RunTask,
  SharedSourceSetter,
  SharedSourceState,
  TaskSnapshot,
  WorkflowNavigate,
} from "../../types";
import { SplitPreviewCard, SplitResult } from "./SplitResults";
import { useSplitController } from "./useSplitController";
import type { SplitSourceMode } from "./splitModel";

export type SourceMode = SplitSourceMode;
export { deriveSplitOutputPrefix } from "./splitModel";

type SplitPanelProps = {
  busy: boolean;
  runTask: RunTask;
  sharedSource?: SharedSourceState | null;
  backendTasks?: TaskSnapshot[];
  onSharedSourceChange: SharedSourceSetter;
  onNavigate: WorkflowNavigate;
};

export function SplitPanel({ busy, runTask, sharedSource, backendTasks, onSharedSourceChange, onNavigate }: SplitPanelProps) {
  const controller = useSplitController({ busy, runTask, sharedSource, backendTasks, onSharedSourceChange });
  const {
    sourceMode,
    inputPath,
    jsonContent,
    prefix,
    chunkSize,
    preview,
    summary,
    errorMessage,
    overwriteSummary,
    visibleTaskProgress,
    sourceReady,
    detectedKind,
    validationIssue,
    canExecute,
    sourceNotice,
    actions,
  } = controller;
  const recoveredTask = latestCompletedTask(backendTasks, ["split"]);

  return (
    <Panel title="超大 Sub2API JSON 分片" icon={<Scissors />} className="split-tool-panel">
      <p className="split-page-summary">选择一个 Sub2API 来源，确认预计分片数量后再写入；目标文件冲突会先提示确认。</p>
      {busy && <TaskRunningBanner message="正在处理分片任务" detail="预览只读取来源，确认分片前会检查输出路径冲突。" />}
      {visibleTaskProgress && (
        <TaskProgressCard
          title={visibleTaskProgress.kind === "preflight" ? "输出预检进度" : "Sub2API 分片进度"}
          progress={visibleTaskProgress.progress}
          stats={visibleTaskProgress.progress.counts.parts ? [{ label: "分片", value: visibleTaskProgress.progress.counts.parts }] : []}
          onCancel={actions.cancelSplit}
        />
      )}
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
              <button className={sourceMode === "path" ? "selected" : ""} onClick={() => actions.changeSourceMode("path")} disabled={busy}>
                文件
              </button>
              <button className={sourceMode === "inline" ? "selected" : ""} onClick={() => actions.changeSourceMode("inline")} disabled={busy}>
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
            onInputPathChange={actions.updateInputPath}
            onJsonContentChange={actions.updateJsonContent}
            onBrowse={actions.pickFile}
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
              onChange={actions.updatePrefix}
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
                onChange={(event) => actions.updateChunkSize(Number(event.target.value))}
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
            <button className="secondary" onClick={actions.refreshPreview} disabled={!sourceReady || busy}>
              <Eye size={17} />
              生成预览
            </button>
          </div>
        </section>
      </div>

      {preview && (
        <SplitPreviewCard
          preview={preview}
          validationIssue={validationIssue}
          canExecute={canExecute}
          busy={busy}
          onExecute={actions.prepareExecute}
        />
      )}
      {summary && <SplitResult summary={summary} onNavigate={onNavigate} />}
      {!summary && recoveredTask && <TaskRecoveryCard task={recoveredTask} title="上次 Sub2API 分片结果" />}
      <OverwriteConfirmDialog
        summary={overwriteSummary}
        busy={busy}
        onCancel={actions.cancelOverwrite}
        onConfirm={actions.confirmOverwrite}
      />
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

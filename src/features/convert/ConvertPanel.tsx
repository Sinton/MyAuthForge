import { ArrowLeftRight, FileJson, Play, Wand2 } from "lucide-react";
import {
  OverwriteConfirmDialog,
  PageIntro,
  Panel,
  ScenarioCard,
  TaskProgressCard,
  TaskRecoveryCard,
  TaskResultCard,
  TaskRunningBanner,
} from "../../components/ui";
import { latestCompletedTask } from "../../lib/tasks";
import { detectedKindLabel } from "../../lib/workflow";
import type {
  AppendLog,
  RunTask,
  SharedSourceSetter,
  SharedSourceState,
  TaskProgressEvent,
  TaskSnapshot,
  WorkflowNavigate,
} from "../../types";
import { ConvertOutputSettings } from "./ConvertOutputSettings";
import { ConvertResult, ReverseResult } from "./ConvertResults";
import { ConvertSourcePicker } from "./ConvertSourcePicker";
import { ConvertSourceSummary } from "./ConvertSourceSummary";
import { LargeOutputConfirmDialog } from "./LargeOutputConfirmDialog";
import { isConvertSummary } from "./convertModel";
import { useConvertController, type ActiveConvertProgress } from "./useConvertController";

type ConvertPanelProps = {
  busy: boolean;
  runTask: RunTask;
  appendLog: AppendLog;
  sharedSource?: SharedSourceState | null;
  backendTasks?: TaskSnapshot[];
  onSharedSourceChange: SharedSourceSetter;
  onNavigate: WorkflowNavigate;
};

export function ConvertPanel({ busy, runTask, appendLog, sharedSource, backendTasks, onSharedSourceChange, onNavigate }: ConvertPanelProps) {
  const controller = useConvertController({ busy, runTask, appendLog, sharedSource, backendTasks, onSharedSourceChange });
  const {
    mode,
    sourceMode,
    inputSources,
    outputPreferences,
    jsonContent,
    recursive,
    result,
    errorMessage,
    sourcePreview,
    sourcePreviewLoading,
    sourcePreviewError,
    overwriteSummary,
    largeOutputPreflight,
    activeSourceIssue,
    sourceReady,
    detectedKind,
    recommendedMode,
    reverseBatchIssue,
    outputIssue,
    visibleTaskProgress,
    actions,
  } = controller;
  const { forwardMode, reverseMode, outputPath, outputDir, chunkSize, reverseBatchSize } = outputPreferences;
  const recoveredTask = latestCompletedTask(backendTasks, mode === "toSub2api" ? ["convert"] : ["reverse"]);

  return (
    <Panel title="CPA / Token 与 Sub2API 互转" icon={<ArrowLeftRight />}>
      <PageIntro
        title="把账号 JSON 安全地合并或拆回"
        description="先确认来源和输出，再执行写入；如果目标文件已存在，会先提示你确认覆盖。"
      />
      {busy && <TaskRunningBanner message="正在处理账号 JSON" detail="大目录会先解析来源并检查输出路径冲突，请稍等。" />}
      {visibleTaskProgress && (
        <ConvertTaskProgressPanel
          kind={visibleTaskProgress.kind}
          progress={visibleTaskProgress.progress}
          onCancel={actions.cancelConvertTask}
        />
      )}
      {errorMessage && (
        <TaskResultCard
          title="任务执行失败"
          conclusion={{ tone: "error", title: "本次转换没有完成", description: errorMessage }}
          emptyText="请根据错误提示调整来源或输出路径后重试。"
        />
      )}
      <div className="task-workbench">
        <div className="scenario-grid" aria-label="转换场景">
          <ScenarioCard
            title="CPA/Token 合并为 Sub2API"
            description="把目录或单个认证 JSON 汇总成一个 Sub2API 账号文件。"
            icon={<ArrowLeftRight size={18} />}
            selected={mode === "toSub2api"}
            disabled={busy}
            badge={recommendedMode === "toSub2api" ? "推荐" : undefined}
            meta="适合批量导入、统一分片"
            onClick={() => actions.switchConvertMode("toSub2api")}
          />
          <ScenarioCard
            title="Sub2API 拆回 CPA/Token"
            description="把 Sub2API accounts 拆成多个单账号 token JSON。"
            icon={<FileJson size={18} />}
            selected={mode === "toCpa"}
            disabled={busy}
            badge={recommendedMode === "toCpa" ? "推荐" : undefined}
            meta="适合回到认证文件管理"
            onClick={() => actions.switchConvertMode("toCpa")}
          />
        </div>

        {detectedKind !== "unknown" && (
          <div className={recommendedMode === mode ? "source-alert success" : "source-alert"}>
            <Wand2 size={16} />
            已识别为 {detectedKindLabel(detectedKind)}，
            {recommendedMode === mode ? "当前转换方向匹配。" : "建议切换到推荐转换方向。"}
            {recommendedMode && recommendedMode !== mode && (
              <button type="button" className="secondary compact" onClick={() => actions.switchConvertMode(recommendedMode)}>
                切换推荐方向
              </button>
            )}
          </div>
        )}

        <section className="task-step-card">
          <StepHead index={1} title="选择来源" description="直接选择文件、拖入目录或粘贴 JSON；当前只会处理选中的输入方式。" />
          <ConvertSourcePicker
            mode={mode}
            sourceMode={sourceMode}
            sources={inputSources}
            jsonContent={jsonContent}
            recursive={recursive}
            busy={busy}
            issue={activeSourceIssue}
            onSourceModeChange={actions.changeSourceMode}
            onPickFiles={actions.pickInputFiles}
            onPickDirectory={actions.pickInputDirectory}
            onPathsDropped={actions.handleDroppedPaths}
            onRemoveSource={actions.removeInputSource}
            onClearSources={actions.clearInputSources}
            onJsonContentChange={actions.updateJsonContent}
            onRecursiveChange={actions.updateRecursive}
          />
          <ConvertSourceSummary mode={mode} loading={sourcePreviewLoading} summary={sourcePreview} error={sourcePreviewError} />
        </section>

        <section className="task-step-card">
          <StepHead index={2} title="选择输出方式" description="页面 JSON、单文件、分片或批次目录由你明确选择，不再通过空路径切换。" />
          <ConvertOutputSettings
            mode={mode}
            forwardMode={forwardMode}
            reverseMode={reverseMode}
            outputPath={outputPath}
            outputDir={outputDir}
            chunkSize={chunkSize}
            reverseBatchSize={reverseBatchSize}
            busy={busy}
            issue={outputIssue}
            onForwardModeChange={(value) => actions.updateOutputPreferences({ forwardMode: value })}
            onReverseModeChange={(value) => actions.updateOutputPreferences({ reverseMode: value })}
            onOutputPathChange={(value) => actions.updateOutputPreferences({ outputPath: value })}
            onOutputDirChange={(value) => actions.updateOutputPreferences({ outputDir: value })}
            onChunkSizeChange={(value) => actions.updateOutputPreferences({ chunkSize: value })}
            onReverseBatchSizeChange={(value) => actions.updateOutputPreferences({ reverseBatchSize: value })}
            onPickOutput={actions.pickOutput}
          />
        </section>

        <section className="task-step-card">
          <StepHead index={3} title="执行转换" description="转换完成后只展示可读摘要；原始结果默认折叠，需要时再展开。" />
          <div className="task-action-row">
            <span className="task-hint">{!sourceReady ? "请先提供本次转换来源。" : outputIssue ? outputIssue : "来源和输出方式已就绪，可以开始转换。"}</span>
            <button className="primary" onClick={actions.prepareExecute} disabled={!sourceReady || busy || Boolean(reverseBatchIssue) || Boolean(outputIssue)}>
              <Play size={18} />
              开始转换
            </button>
          </div>
        </section>
      </div>

      {result &&
        (isConvertSummary(result) ? (
          <ConvertResult summary={result} onSharedSourceChange={onSharedSourceChange} onNavigate={onNavigate} />
        ) : (
          <ReverseResult summary={result} onSharedSourceChange={onSharedSourceChange} onNavigate={onNavigate} />
        ))}
      {!result && recoveredTask && <TaskRecoveryCard task={recoveredTask} title="上次账号互转结果" />}
      <LargeOutputConfirmDialog
        accounts={largeOutputPreflight?.summary.accounts ?? 0}
        chunkSize={chunkSize}
        busy={busy}
        onCancel={actions.cancelLargeOutput}
        onContinueSingle={actions.continueLargeSingleFile}
        onSwitchToChunks={actions.switchLargeOutputToChunks}
      />
      <OverwriteConfirmDialog
        summary={overwriteSummary}
        busy={busy}
        onCancel={actions.cancelOverwrite}
        onConfirm={actions.confirmOverwrite}
      />
    </Panel>
  );
}

export function ConvertTaskProgressPanel({
  kind,
  progress,
  onCancel,
}: {
  kind: ActiveConvertProgress["kind"];
  progress: TaskProgressEvent;
  onCancel?: () => void | Promise<void>;
}) {
  const generated = progress.counts.generated ?? 0;
  const batches = progress.counts.batches ?? 0;
  const parts = progress.counts.parts ?? 0;
  const title = kind === "reverse" ? "CPA 反导出进度" : kind === "preflight" ? "输出预检进度" : "账号合并进度";
  const stats = [
    ...(kind === "reverse" ? [{ label: "已生成", value: generated }] : []),
    ...(batches > 0 ? [{ label: "批次", value: batches }] : []),
    ...(parts > 0 ? [{ label: "分片", value: parts }] : []),
  ];

  return <TaskProgressCard title={title} progress={progress} stats={stats} className="convert-progress-card" onCancel={onCancel} />;
}

export function ReverseProgressPanel({ progress, onCancel }: { progress: TaskProgressEvent; onCancel?: () => void | Promise<void> }) {
  return <ConvertTaskProgressPanel kind="reverse" progress={progress} onCancel={onCancel} />;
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

export { validateReverseBatchSize } from "./convertModel";

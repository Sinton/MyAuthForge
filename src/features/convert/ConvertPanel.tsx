import { useEffect, useMemo, useState } from "react";
import { AlertTriangle, ArrowLeftRight, Clipboard, FileJson, Play, RotateCcw, Save, Scissors, Wand2 } from "lucide-react";
import { selectDirectory, selectJsonFile, selectJsonFiles, selectSaveJson } from "../../api/dialog";
import { checkOutputConflicts, convertToSub2api, listenReverseProgress, sub2apiToCpa } from "../../api/tauri";
import { Field, OverwriteConfirmDialog, PageIntro, Panel, ScenarioCard, TaskResultCard, TaskRunningBanner, WorkflowActionBar } from "../../components/ui";
import { DEFAULT_EXPORT, MAX_CHUNK_SIZE } from "../../lib/constants";
import { createSharedSource, detectJsonKindFromContent, detectJsonKindFromPath, detectedKindLabel, recommendedConvertMode, sourceKindFromPath } from "../../lib/workflow";
import type {
  AppendLog,
  ConvertRequest,
  ConvertSummary,
  NamedJsonContent,
  OutputConflictSummary,
  ReverseRequest,
  ReverseSummary,
  RunTask,
  SharedSourceSetter,
  SharedSourceState,
  TaskFileItem,
  TaskProgressEvent,
  WorkflowNavigate,
} from "../../types";
import { ConvertSourcePicker } from "./ConvertSourcePicker";
import type { ConvertMode, ConvertSourceItem, ConvertSourceKind, ConvertSourceMode } from "./ConvertSourcePicker";

type ConvertPanelProps = {
  busy: boolean;
  runTask: RunTask;
  appendLog: AppendLog;
  sharedSource?: SharedSourceState | null;
  onSharedSourceChange: SharedSourceSetter;
  onNavigate: WorkflowNavigate;
};

export function ConvertPanel({ busy, runTask, appendLog, sharedSource, onSharedSourceChange, onNavigate }: ConvertPanelProps) {
  const [mode, setMode] = useState<ConvertMode>("toSub2api");
  const [sourceMode, setSourceMode] = useState<ConvertSourceMode>("path");
  const [advancedOutputOpen, setAdvancedOutputOpen] = useState(false);
  const [inputSources, setInputSources] = useState<ConvertSourceItem[]>([]);
  const [outputPath, setOutputPath] = useState(`${DEFAULT_EXPORT}\\sub2api-account-cpa-all.json`);
  const [outputDir, setOutputDir] = useState("..\\..\\sources\\exported_tokens");
  const [jsonContent, setJsonContent] = useState("");
  const [recursive, setRecursive] = useState(true);
  const [autoSplit, setAutoSplit] = useState(false);
  const [chunkSize, setChunkSize] = useState(MAX_CHUNK_SIZE);
  const [groupReverseBatches, setGroupReverseBatches] = useState(true);
  const [reverseBatchSize, setReverseBatchSize] = useState(MAX_CHUNK_SIZE);
  const [reverseProgress, setReverseProgress] = useState<TaskProgressEvent | null>(null);
  const [result, setResult] = useState<ConvertSummary | ReverseSummary | null>(null);
  const [errorMessage, setErrorMessage] = useState("");
  const [sourceIssue, setSourceIssue] = useState("");
  const [overwriteSummary, setOverwriteSummary] = useState<OutputConflictSummary | null>(null);
  const [pendingOverwriteMode, setPendingOverwriteMode] = useState<ConvertMode | null>(null);

  const primarySourcePath = inputSources[0]?.path ?? "";
  const hasPath = inputSources.length > 0;
  const hasInline = jsonContent.trim().length > 0;
  const fileSourceIssue = useMemo(() => validateFileSources(mode, inputSources), [inputSources, mode]);
  const activeSourceIssue = sourceMode === "path" ? sourceIssue || fileSourceIssue : "";
  const sourceReady = sourceMode === "path" ? hasPath && !activeSourceIssue : hasInline;
  const detectedKind = useMemo(
    () => (sourceMode === "inline" ? detectJsonKindFromContent(jsonContent) : primarySourcePath ? detectJsonKindFromPath(primarySourcePath) : "unknown"),
    [jsonContent, primarySourcePath, sourceMode],
  );
  const recommendedMode = recommendedConvertMode(detectedKind);
  const reverseBatchIssue = mode === "toCpa" && groupReverseBatches ? validateReverseBatchSize(reverseBatchSize) : "";

  useEffect(() => {
    if (!sharedSource?.sourcePath) return;
    setInputSources([convertSourceItem(sharedSource.sourcePath, sharedSource.sourceKind)]);
    setSourceMode("path");
    setSourceIssue("");
    if (sharedSource.detectedKind === "sub2api") setMode("toCpa");
    if (sharedSource.detectedKind === "cpa-token") setMode("toSub2api");
  }, [sharedSource?.updatedAtMs]);

  const resetSourceOutcome = () => {
    setResult(null);
    setErrorMessage("");
    setOverwriteSummary(null);
    setPendingOverwriteMode(null);
  };

  const switchConvertMode = (nextMode: ConvertMode) => {
    if (nextMode === mode) return;
    setMode(nextMode);
    setSourceMode("path");
    setInputSources([]);
    setJsonContent("");
    setSourceIssue("");
    onSharedSourceChange(null);
    resetSourceOutcome();
  };

  const updateSources = (items: ConvertSourceItem[], replace = false) => {
    const next = dedupeSources(replace ? items : [...inputSources, ...items]);
    setInputSources(next);
    setSourceIssue("");
    resetSourceOutcome();
    const first = next[0];
    if (first) {
      onSharedSourceChange(createSharedSource({ sourcePath: first.path, origin: "convert", sourceKind: first.kind }));
    } else {
      onSharedSourceChange(null);
    }
  };

  const pickInputDirectory = async () => {
    const selected = await selectDirectory();
    if (selected) {
      updateSources([{ path: selected, kind: "directory" }]);
    }
  };

  const pickInputFiles = async () => {
    if (mode === "toSub2api") {
      const selected = await selectJsonFiles();
      if (selected.length > 0) updateSources(selected.map((path) => ({ path, kind: "file" })));
      return;
    }

    const selected = await selectJsonFile();
    if (selected) updateSources([{ path: selected, kind: "file" }], true);
  };

  const handleDroppedPaths = (paths: string[]) => {
    const cleanPaths = paths.map((path) => path.trim()).filter(Boolean);
    if (mode === "toCpa") {
      if (cleanPaths.length !== 1) {
        setSourceIssue("Sub2API → CPA/Token 每次只能处理一个 JSON 文件，请重新拖入。");
        return;
      }
      if (!isJsonPath(cleanPaths[0])) {
        setSourceIssue("反向转换只接受单个 .json 文件，不支持目录或其他文件类型。");
        return;
      }
      updateSources([{ path: cleanPaths[0], kind: "file" }], true);
      return;
    }

    updateSources(cleanPaths.map((path) => convertSourceItem(path)));
  };

  const removeInputSource = (path: string) => {
    const next = inputSources.filter((source) => source.path !== path);
    setInputSources(next);
    setSourceIssue("");
    resetSourceOutcome();
    const first = next[0];
    onSharedSourceChange(first ? createSharedSource({ sourcePath: first.path, origin: "convert", sourceKind: first.kind }) : null);
  };

  const clearInputSources = () => {
    setInputSources([]);
    setSourceIssue("");
    onSharedSourceChange(null);
    resetSourceOutcome();
  };

  const changeSourceMode = (nextMode: ConvertSourceMode) => {
    setSourceMode(nextMode);
    setSourceIssue("");
    const first = inputSources[0];
    onSharedSourceChange(nextMode === "path" && first ? createSharedSource({ sourcePath: first.path, origin: "convert", sourceKind: first.kind }) : null);
    resetSourceOutcome();
  };

  const pickOutput = async () => {
    if (mode === "toSub2api") {
      const selected = await selectSaveJson(outputPath);
      if (selected) setOutputPath(selected);
      return;
    }

    const selected = await selectDirectory();
    if (selected) setOutputDir(selected);
  };

  const buildConvertRequest = (overwriteExisting = false): ConvertRequest => ({
    input_paths: sourceMode === "path" ? inputSources.map((source) => source.path) : [],
    json_contents: sourceMode === "inline" ? [{ name: "inline.json", content: jsonContent }] : [],
    recursive,
    output_path: outputPath.trim() || null,
    chunk_size: autoSplit && chunkSize > 0 ? chunkSize : null,
    output_prefix: autoSplit && outputPath.trim() ? outputPath.replace(/\.json$/i, "") : null,
    overwrite_existing: overwriteExisting,
  });

  const buildReverseRequest = (overwriteExisting = false, taskId?: string): ReverseRequest => ({
    input_path: sourceMode === "path" ? primarySourcePath : null,
    json_content: sourceMode === "inline" ? jsonContent : null,
    output_dir: outputDir.trim() || null,
    batch_size: groupReverseBatches ? reverseBatchSize : null,
    task_id: taskId ?? null,
    overwrite_existing: overwriteExisting,
  });

  const runConvertMode = async (targetMode: ConvertMode, overwriteExisting = false) => {
    setErrorMessage("");
    try {
      if (targetMode === "toSub2api") {
        const summary = await runTask("CPA/Token → Sub2API", () => convertToSub2api(buildConvertRequest(overwriteExisting)), "convert");
        if (summary) {
          setResult(summary);
          appendLog("转换摘要已生成", "success", convertLogDetail(summary), "convert");
        }
        return;
      }

      const taskId = createTaskId("reverse");
      setReverseProgress(initialReverseProgress(taskId));
      let unlisten = () => {};
      try {
        unlisten = await listenReverseProgress((progress) => {
          if (progress.task_id === taskId) setReverseProgress(progress);
        });
        const summary = await runTask("Sub2API → CPA/Token", () => sub2apiToCpa(buildReverseRequest(overwriteExisting, taskId)), "convert");
        if (summary) {
          setResult(summary);
          appendLog("反导出已生成单账号 token JSON，refresh/access/id token 会被保留。", "info", convertLogDetail(summary), "convert");
        }
      } finally {
        unlisten();
        setReverseProgress(null);
      }
    } catch (error) {
      setErrorMessage(error instanceof Error ? error.message : String(error));
    }
  };

  const prepareExecute = async () => {
    if (busy) return;
    if (!sourceReady) {
      appendLog(activeSourceIssue || "转换来源为空，请先选择文件或粘贴 JSON。", "warning", { mode, sourceMode }, "convert");
      return;
    }

    setErrorMessage("");
    const targetMode = mode;
    if (targetMode === "toCpa" && reverseBatchIssue) {
      appendLog(reverseBatchIssue, "warning", { batch_size: reverseBatchSize }, "convert");
      return;
    }
    try {
      const summary = await runTask(
        "输出覆盖预检",
        () =>
          checkOutputConflicts(
            targetMode === "toSub2api"
              ? { task: "convert_to_sub2api", convert: buildConvertRequest(false) }
              : { task: "sub2api_to_cpa", reverse: buildReverseRequest(false) },
          ),
        "convert",
      );
      if (summary?.conflicts.length) {
        setPendingOverwriteMode(targetMode);
        setOverwriteSummary(summary);
        return;
      }
      await runConvertMode(targetMode, false);
    } catch (error) {
      setErrorMessage(error instanceof Error ? error.message : String(error));
    }
  };

  const confirmOverwrite = async () => {
    const targetMode = pendingOverwriteMode;
    setOverwriteSummary(null);
    setPendingOverwriteMode(null);
    if (!targetMode) return;
    await runConvertMode(targetMode, true);
  };

  return (
    <Panel title="CPA / Token 与 Sub2API 互转" icon={<ArrowLeftRight />}>
      <PageIntro
        title="把账号 JSON 安全地合并或拆回"
        description="先确认来源和输出，再执行写入；如果目标文件已存在，会先提示你确认覆盖。"
      />
      {busy && <TaskRunningBanner message="正在处理账号 JSON" detail="大目录会先做覆盖预检和本地解析，请稍等。" />}
      {reverseProgress && <ReverseProgressPanel progress={reverseProgress} />}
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
            onClick={() => switchConvertMode("toSub2api")}
          />
          <ScenarioCard
            title="Sub2API 拆回 CPA/Token"
            description="把 Sub2API accounts 拆成多个单账号 token JSON。"
            icon={<FileJson size={18} />}
            selected={mode === "toCpa"}
            disabled={busy}
            badge={recommendedMode === "toCpa" ? "推荐" : undefined}
            meta="适合回到认证文件管理"
            onClick={() => switchConvertMode("toCpa")}
          />
        </div>

        {detectedKind !== "unknown" && (
          <div className={recommendedMode === mode ? "source-alert success" : "source-alert"}>
            <Wand2 size={16} />
            已识别为 {detectedKindLabel(detectedKind)}，
            {recommendedMode === mode ? "当前转换方向匹配。" : "建议切换到推荐转换方向。"}
            {recommendedMode && recommendedMode !== mode && (
              <button type="button" className="secondary compact" onClick={() => switchConvertMode(recommendedMode)}>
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
            onSourceModeChange={changeSourceMode}
            onPickFiles={pickInputFiles}
            onPickDirectory={pickInputDirectory}
            onPathsDropped={handleDroppedPaths}
            onRemoveSource={removeInputSource}
            onClearSources={clearInputSources}
            onJsonContentChange={(value) => {
              setJsonContent(value);
              resetSourceOutcome();
            }}
            onRecursiveChange={setRecursive}
          />
        </section>

        <section className="task-step-card">
          <StepHead index={2} title="输出设置" description="输出路径用于写入磁盘；留空则只在结果中生成可复制 JSON。" />
          <div className="grid">
            <Field
              label={mode === "toSub2api" ? "输出文件路径" : "输出目录"}
              value={mode === "toSub2api" ? outputPath : outputDir}
              onChange={mode === "toSub2api" ? setOutputPath : setOutputDir}
              onBrowse={pickOutput}
              disabled={busy}
              browseControl={
                <button type="button" className="secondary browse" onClick={pickOutput} disabled={busy}>
                  <Save size={16} />
                  选择
                </button>
              }
              description={mode === "toSub2api" ? "生成一个 Sub2API JSON 主文件；为空则不写入磁盘。" : "每个账号生成一个认证 JSON；大批量反导出必须选择输出目录。"}
            />
          </div>

          {mode === "toCpa" && (
            <ReverseBatchSettings
              enabled={groupReverseBatches}
              batchSize={reverseBatchSize}
              busy={busy}
              issue={reverseBatchIssue}
              onEnabledChange={setGroupReverseBatches}
              onBatchSizeChange={setReverseBatchSize}
            />
          )}

          {mode === "toSub2api" && (
            <details className="advanced-panel" open={advancedOutputOpen} onToggle={(event) => setAdvancedOutputOpen(event.currentTarget.open)}>
              <summary>高级输出：自动分片</summary>
              <div className="advanced-panel-body">
                <div className="options">
                  <label>
                    <input type="checkbox" checked={autoSplit} onChange={(event) => setAutoSplit(event.target.checked)} disabled={busy} />
                    自动生成分片文件
                  </label>
                  <span className="muted-option">开启后会按每片账号数生成 part 文件；关闭时只生成主文件。</span>
                </div>
                {autoSplit && (
                  <label className="field small">
                    <span>每片账号数</span>
                    <input
                      type="number"
                      value={chunkSize}
                      min={1}
                      max={MAX_CHUNK_SIZE}
                      onChange={(event) => setChunkSize(Number(event.target.value))}
                      disabled={busy}
                    />
                    <small className="field-description">范围 1-{MAX_CHUNK_SIZE}；需要复杂分片时可在“Sub2API 分片”页继续处理。</small>
                  </label>
                )}
              </div>
            </details>
          )}
        </section>

        <section className="task-step-card">
          <StepHead index={3} title="执行转换" description="转换完成后只展示可读摘要；原始结果默认折叠，需要时再展开。" />
          <div className="task-action-row">
            <span className="task-hint">{sourceReady ? "来源已就绪，可以开始转换。" : "请先提供本次转换来源。"}</span>
            <button className="primary" onClick={prepareExecute} disabled={!sourceReady || busy || Boolean(reverseBatchIssue)}>
              <Play size={18} />
              开始转换
            </button>
          </div>
        </section>
      </div>

      {result &&
        (isConvertSummary(result) ? (
          <ConvertResult summary={result} sourcePath={primarySourcePath} onSharedSourceChange={onSharedSourceChange} onNavigate={onNavigate} />
        ) : (
          <ReverseResult summary={result} sourcePath={primarySourcePath} onSharedSourceChange={onSharedSourceChange} onNavigate={onNavigate} />
        ))}
      <OverwriteConfirmDialog summary={overwriteSummary} busy={busy} onCancel={() => setOverwriteSummary(null)} onConfirm={confirmOverwrite} />
    </Panel>
  );
}

export function ReverseBatchSettings({
  enabled,
  batchSize,
  busy,
  issue,
  onEnabledChange,
  onBatchSizeChange,
}: {
  enabled: boolean;
  batchSize: number;
  busy: boolean;
  issue: string;
  onEnabledChange: (enabled: boolean) => void;
  onBatchSizeChange: (size: number) => void;
}) {
  return (
    <div className="reverse-batch-settings">
      <div className="options">
        <label>
          <input type="checkbox" checked={enabled} onChange={(event) => onEnabledChange(event.target.checked)} disabled={busy} />
          按批次目录分组
        </label>
        <span className="muted-option">CPA 仍保持一个账号一个 JSON，只按目录分组管理。</span>
      </div>
      {enabled && (
        <label className="field small">
          <span>每批账号数</span>
          <input
            type="number"
            value={batchSize}
            min={1}
            max={5000}
            onChange={(event) => onBatchSizeChange(Number(event.target.value))}
            disabled={busy}
          />
          <small className="field-description">默认 300 个一批，输出为 batch-001、batch-002 等目录。</small>
        </label>
      )}
      {issue && (
        <div className="source-alert error">
          <AlertTriangle size={16} />
          {issue}
        </div>
      )}
    </div>
  );
}

export function ReverseProgressPanel({ progress }: { progress: TaskProgressEvent }) {
  const percent = progress.total > 0 ? Math.min(100, Math.round((progress.processed / progress.total) * 100)) : 0;
  const pending = Math.max(0, progress.total - progress.processed);
  const generated = progress.counts.generated ?? 0;
  const batches = progress.counts.batches ?? 0;

  return (
    <div className="run-progress-card convert-progress-card" aria-label={`CPA 反导出进度 ${percent}%`}>
      <div className="run-progress-head">
        <strong>CPA 反导出进度</strong>
        <span>{percent}%</span>
      </div>
      <div className="run-progress-track">
        <span style={{ width: `${percent}%` }} />
      </div>
      <div className="run-progress-meta">
        <span>{progress.total > 0 ? `已处理 ${progress.processed} / ${progress.total}` : "正在读取来源"}</span>
        <span>已生成 {generated}</span>
        {batches > 0 && <span>批次 {batches}</span>}
        {progress.total > 0 && <span>待处理 {pending}</span>}
        <span>{progress.message}</span>
      </div>
    </div>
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

function ConvertResult({
  summary,
  sourcePath,
  onSharedSourceChange,
  onNavigate,
}: {
  summary: ConvertSummary;
  sourcePath: string;
  onSharedSourceChange: SharedSourceSetter;
  onNavigate: WorkflowNavigate;
}) {
  const splitPath = summary.output_path ?? summary.part_files[0] ?? "";
  const outputSource = splitPath
    ? createSharedSource({ sourcePath: splitPath, origin: "convert", sourceKind: "file", detectedKind: "sub2api" })
    : null;

  return (
    <TaskResultCard
      title="Sub2API 转换结果"
      description="已按账号维度汇总转换结果，必要时可展开原始数据排查。"
      conclusion={{
        tone: summary.skipped_invalid || summary.issues.length ? "warning" : "success",
        title: summary.output_path || summary.part_files.length ? `已生成 ${convertFiles(summary).length} 个输出项` : "已生成内存 JSON",
        description: summary.skipped_invalid || summary.issues.length ? "部分账号未能转换，请查看问题列表。" : "转换完成，可继续分片或复制输出路径。",
      }}
      metrics={[
        { label: "输入文件", value: summary.input_files, tone: "blue" },
        { label: "粘贴 JSON", value: summary.input_contents, tone: "muted" },
        { label: "输出账号", value: summary.accounts, tone: "green" },
        { label: "重复跳过", value: summary.duplicates_skipped, tone: summary.duplicates_skipped ? "amber" : "muted" },
        { label: "无效跳过", value: summary.skipped_invalid, tone: summary.skipped_invalid ? "red" : "muted" },
      ]}
      files={convertFiles(summary)}
      issues={summary.issues.map((message) => ({ message, tone: "warning" }))}
      raw={summary}
    >
      <WorkflowActionBar
        title="下一步动作"
        description="转换完成后可以继续处理输出，或回到来源预检。"
        actions={[
          {
            key: "copy-output",
            label: summary.output_path ? "复制输出路径" : "复制内存 JSON",
            description: summary.output_path ? "复制主输出文件路径" : "复制未写入磁盘的 JSON",
            icon: <Clipboard size={15} />,
            disabled: !summary.output_path && !summary.json_text,
            onSelect: () => copyText(summary.output_path ?? summary.json_text ?? ""),
          },
          {
            key: "split",
            label: "继续分片",
            description: splitPath ? "带入 Sub2API 输出文件" : "需要先写入输出文件",
            icon: <Scissors size={15} />,
            tone: "primary",
            disabled: !outputSource,
            onSelect: () => {
              if (!outputSource) return;
              onSharedSourceChange(outputSource);
              onNavigate("split", outputSource);
            },
          },
          {
            key: "scan",
            label: "返回预检",
            description: "回到来源目录检查",
            icon: <RotateCcw size={15} />,
            onSelect: () => onNavigate("scan", createSharedSource({ sourcePath, origin: "convert", sourceKind: sourceKindFromPath(sourcePath) })),
          },
        ]}
      />
    </TaskResultCard>
  );
}

function ReverseResult({
  summary,
  sourcePath,
  onSharedSourceChange,
  onNavigate,
}: {
  summary: ReverseSummary;
  sourcePath: string;
  onSharedSourceChange: SharedSourceSetter;
  onNavigate: WorkflowNavigate;
}) {
  const outputSource = summary.output_dir
    ? createSharedSource({ sourcePath: summary.output_dir, origin: "convert", sourceKind: "directory", detectedKind: "cpa-token" })
    : null;

  return (
    <TaskResultCard
      title="CPA/Token 反导出结果"
      description="每个账号生成一个 token JSON；启用批次分组后按 batch-001、batch-002 等目录写出。"
      conclusion={{
        tone: summary.skipped ? "warning" : "success",
        title: summary.output_dir
          ? `已写入 ${summary.written} 个认证文件${summary.batches ? `，共 ${summary.batches} 个批次` : ""}`
          : `已生成 ${summary.files.length} 个内存文件`,
        description: summary.skipped ? "部分账号缺少 email 已跳过，请检查来源数据。" : "反导出完成，可继续用于预检或互转。",
      }}
      metrics={[
        { label: "读取账号", value: summary.accounts, tone: "blue" },
        { label: "写入文件", value: summary.written, tone: "green" },
        { label: "批次目录", value: summary.batches, tone: summary.batches ? "green" : "muted" },
        { label: "每批账号", value: summary.batch_size ?? "未分组", tone: "muted" },
        { label: "跳过账号", value: summary.skipped, tone: summary.skipped ? "amber" : "muted" },
        { label: "内存文件", value: summary.files.length, tone: summary.files.length ? "blue" : "muted" },
      ]}
      files={reverseFiles(summary)}
      issues={summary.skipped ? [{ message: `${summary.skipped} 个账号缺少 email，已跳过。`, tone: "warning" }] : []}
      raw={summary}
    >
      <WorkflowActionBar
        title="下一步动作"
        description="反导出后可以复制输出目录，或把目录继续用于互转/预检。"
        actions={[
          {
            key: "copy-output",
            label: summary.output_dir ? "复制输出目录" : "复制内存文件",
            description: summary.output_dir ? "复制 CPA/Token 输出目录" : "复制第一个内存 JSON",
            icon: <Clipboard size={15} />,
            disabled: !summary.output_dir && summary.files.length === 0,
            onSelect: () => copyText(summary.output_dir ?? summary.files[0]?.content ?? ""),
          },
          {
            key: "to-convert",
            label: "继续互转",
            description: outputSource ? "带入导出目录" : "需要先写入目录",
            icon: <ArrowLeftRight size={15} />,
            tone: "primary",
            disabled: !outputSource,
            onSelect: () => {
              if (!outputSource) return;
              onSharedSourceChange(outputSource);
              onNavigate("convert", outputSource);
            },
          },
          {
            key: "scan",
            label: "返回预检",
            description: "检查原始来源",
            icon: <RotateCcw size={15} />,
            onSelect: () => onNavigate("scan", createSharedSource({ sourcePath, origin: "convert", sourceKind: sourceKindFromPath(sourcePath) })),
          },
        ]}
      />
    </TaskResultCard>
  );
}

function convertFiles(summary: ConvertSummary): TaskFileItem[] {
  const files: TaskFileItem[] = [];
  if (summary.output_path) files.push({ path: summary.output_path });
  if (summary.json_text) files.push({ name: "sub2api-output.json", content: summary.json_text });
  files.push(...summary.part_files.map((path) => ({ path })));
  files.push(...namedContentFiles(summary.part_texts));
  return files;
}

function reverseFiles(summary: ReverseSummary): TaskFileItem[] {
  if (summary.output_dir && summary.written > 0) {
    return [{ name: "输出目录", path: summary.output_dir }];
  }
  return namedContentFiles(summary.files);
}

function namedContentFiles(files: NamedJsonContent[]): TaskFileItem[] {
  return files.map((file) => ({ name: file.name, content: file.content }));
}

function isConvertSummary(summary: ConvertSummary | ReverseSummary): summary is ConvertSummary {
  return "input_files" in summary;
}

function convertLogDetail(summary: ConvertSummary | ReverseSummary) {
  if (isConvertSummary(summary)) {
    return {
      accounts: summary.accounts,
      input_files: summary.input_files,
      input_contents: summary.input_contents,
      duplicates_skipped: summary.duplicates_skipped,
      skipped_invalid: summary.skipped_invalid,
      output_path: summary.output_path,
      part_files: summary.part_files.length,
      issues: summary.issues.length,
    };
  }
  return {
    accounts: summary.accounts,
    written: summary.written,
    skipped: summary.skipped,
    output_dir: summary.output_dir,
    batch_size: summary.batch_size,
    batches: summary.batches,
    memory_files: summary.files.length,
  };
}

function convertSourceItem(path: string, kind?: SharedSourceState["sourceKind"]): ConvertSourceItem {
  let sourceKind: ConvertSourceKind = isJsonPath(path) ? "file" : "unknown";
  if (kind === "file" || kind === "directory") sourceKind = kind;
  return { path: path.trim(), kind: sourceKind };
}

function dedupeSources(sources: ConvertSourceItem[]) {
  const seen = new Set<string>();
  return sources.flatMap((source) => {
    const path = source.path.trim();
    if (!path) return [];
    const key = path.replace(/\\/g, "/").toLocaleLowerCase();
    if (seen.has(key)) return [];
    seen.add(key);
    return [{ ...source, path }];
  });
}

function validateFileSources(mode: ConvertMode, sources: ConvertSourceItem[]) {
  if (mode !== "toCpa" || sources.length === 0) return "";
  if (sources.length > 1) return "Sub2API → CPA/Token 每次只能处理一个 JSON 文件。";
  const source = sources[0];
  if (source.kind === "directory" || !isJsonPath(source.path)) return "反向转换只接受单个 .json 文件，不支持目录。";
  return "";
}

function isJsonPath(path: string) {
  return /\.json$/i.test(path.trim());
}

export function validateReverseBatchSize(value: number) {
  if (!Number.isInteger(value) || value < 1) return "每批账号数必须是大于 0 的整数。";
  if (value > 5000) return "每批账号数不能超过 5000。";
  return "";
}

function createTaskId(prefix: string) {
  return `${prefix}-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
}

function initialReverseProgress(taskId: string): TaskProgressEvent {
  return {
    task_id: taskId,
    phase: "preparing",
    processed: 0,
    total: 0,
    counts: {},
    message: "正在读取并解析 Sub2API JSON",
  };
}

async function copyText(value: string) {
  if (!value || typeof navigator === "undefined" || !navigator.clipboard) return;
  await navigator.clipboard.writeText(value);
}

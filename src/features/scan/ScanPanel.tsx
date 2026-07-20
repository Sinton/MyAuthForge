import { useEffect, useMemo, useState } from "react";
import { ArrowLeftRight, FileJson, FolderSearch, Play, Radar, Scissors } from "lucide-react";
import { selectDirectory } from "../../api/dialog";
import { scanDirectory } from "../../api/tauri";
import { Field, PageIntro, Panel, ScenarioCard, TaskResultCard, TaskRunningBanner, WorkflowActionBar } from "../../components/ui";
import { DEFAULT_SOURCE } from "../../lib/constants";
import { parentDir } from "../../lib/path";
import { bestSub2apiSample, createSharedSource, detectJsonKindFromPath, detectJsonKindFromScan, detectedKindLabel } from "../../lib/workflow";
import type { RunTask, ScanSummary, SharedSourceSetter, SharedSourceState, TaskIssue, WorkflowNavigate } from "../../types";

type ScanPanelProps = {
  busy: boolean;
  runTask: RunTask;
  sharedSource?: SharedSourceState | null;
  onSharedSourceChange: SharedSourceSetter;
  onNavigate: WorkflowNavigate;
};

export function ScanPanel({ busy, runTask, sharedSource, onSharedSourceChange, onNavigate }: ScanPanelProps) {
  const [inputPath, setInputPath] = useState(DEFAULT_SOURCE);
  const [recursive, setRecursive] = useState(true);
  const [summary, setSummary] = useState<ScanSummary | null>(null);
  const [errorMessage, setErrorMessage] = useState("");
  const sourceReady = inputPath.trim().length > 0;

  useEffect(() => {
    if (!sharedSource?.sourcePath) return;
    setInputPath(sharedSource.sourceKind === "file" ? parentDir(sharedSource.sourcePath) || sharedSource.sourcePath : sharedSource.sourcePath);
  }, [sharedSource?.updatedAtMs]);

  const pickDir = async () => {
    const selected = await selectDirectory();
    if (selected) setInputPath(selected);
  };

  const execute = async () => {
    if (!sourceReady || busy) return;
    setErrorMessage("");
    try {
      const result = await runTask("目录预检", () => scanDirectory({ input_path: inputPath, recursive }), "scan");
      if (result) {
        setSummary(result);
        onSharedSourceChange(scanSharedSource(inputPath, result));
      }
    } catch (error) {
      setErrorMessage(error instanceof Error ? error.message : String(error));
    }
  };

  return (
    <Panel title="目录预检" icon={<FolderSearch />}>
      <PageIntro
        title="先看清目录，再进入转换或巡检"
        description="这里只做本地文件统计，不解析 token、不请求网络，适合在处理大目录前确认范围。"
      />
      {busy && <TaskRunningBanner message="正在预检目录" detail="大目录或递归扫描可能需要一些时间。" />}
      {errorMessage && (
        <TaskResultCard
          title="任务执行失败"
          conclusion={{ tone: "error", title: "本次预检没有完成", description: errorMessage }}
          emptyText="请确认目录存在、权限正常，或关闭递归后重试。"
        />
      )}
      <div className="task-workbench">
        <section className="task-step-card">
          <div className="task-step-head">
            <span className="task-step-index">1</span>
            <div>
              <h3>选择待预检目录</h3>
              <p>用于快速判断目录内 JSON 数量和分布，可作为互转或 Codex 巡检前的轻量检查。</p>
            </div>
          </div>
          <Field label="输入目录" value={inputPath} onChange={setInputPath} onBrowse={pickDir} disabled={busy} description="只做本地文件统计，不解析 token、不发起网络请求。" />
          <div className="options">
            <label>
              <input type="checkbox" checked={recursive} onChange={(event) => setRecursive(event.target.checked)} disabled={busy} /> 递归扫描
            </label>
            <span className="muted-option">大目录建议先关闭递归，确认范围后再扩大。</span>
          </div>
          <div className="task-action-row">
            <span className="task-hint">{sourceReady ? "目录路径已就绪，可以开始预检。" : "请先选择或输入目录路径。"}</span>
            <button className="primary" onClick={execute} disabled={!sourceReady || busy}>
              <Play size={18} />
              开始预检
            </button>
          </div>
        </section>

        <section className="task-step-card">
          <div className="task-step-head">
            <span className="task-step-index">2</span>
            <div>
              <h3>预检用途</h3>
              <p>这里不直接改文件；确认目录结构后，可把同一路径用于“账号 JSON 互转”或“Codex 账号巡检”。</p>
            </div>
          </div>
          <div className="source-alert">
            目录预检是辅助入口：它帮你回答“这里有多少 JSON、分布在哪些目录、是否值得进入下一步处理”。
          </div>
        </section>
      </div>

      {summary && <ScanResult inputPath={inputPath} summary={summary} onSharedSourceChange={onSharedSourceChange} onNavigate={onNavigate} />}
    </Panel>
  );
}

function ScanResult({
  inputPath,
  summary,
  onSharedSourceChange,
  onNavigate,
}: {
  inputPath: string;
  summary: ScanSummary;
  onSharedSourceChange: SharedSourceSetter;
  onNavigate: WorkflowNavigate;
}) {
  const directoryRows = useMemo(() => topDirectories(summary.by_directory), [summary.by_directory]);
  const detectedKind = detectJsonKindFromScan(summary);
  const sharedSource = scanSharedSource(inputPath, summary);
  const splitSample = bestSub2apiSample(summary.samples);
  const splitSource = splitSample
    ? createSharedSource({ sourcePath: splitSample, origin: "scan", sourceKind: "file", detectedKind: "sub2api" })
    : null;
  const issues: TaskIssue[] = summary.json_files === 0 ? [{ message: "当前目录未发现 JSON 文件，请检查路径或开启递归扫描。", tone: "warning" }] : [];

  return (
    <TaskResultCard
      title="目录预检结果"
      description="已完成本地文件统计，下面展示样例 JSON 和目录分布。"
      conclusion={{
        tone: summary.json_files ? "success" : "warning",
        title: summary.json_files ? `发现 ${summary.json_files} 个 JSON 文件` : "未发现 JSON 文件",
        description: summary.json_files ? "该路径可以继续用于账号互转或 Codex 巡检。" : "请换目录、开启递归，或检查文件后缀。",
      }}
      metrics={[
        { label: "JSON 文件", value: summary.json_files, tone: summary.json_files ? "green" : "amber" },
        { label: "全部文件", value: summary.total_files, tone: "blue" },
        { label: "涉及目录", value: Object.keys(summary.by_directory).length, tone: "muted" },
      ]}
      issues={issues}
      raw={summary}
    >
      <div className="scenario-grid">
        <ScenarioCard
          title="适合账号互转"
          description={summary.json_files ? "可将该目录带入 CPA/Token ↔ Sub2API 互转。" : "未发现 JSON，暂不建议继续。"}
          icon={<ArrowLeftRight size={18} />}
          selected={summary.json_files > 0}
          disabled={summary.json_files === 0}
          badge={detectedKindLabel(detectedKind)}
          onClick={() => {
            onSharedSourceChange(sharedSource);
            onNavigate("convert", sharedSource);
          }}
        />
        <ScenarioCard
          title="适合 Codex 巡检"
          description={summary.json_files ? "仅带入来源路径，巡检页仍需手动加载/开始巡检。" : "未发现认证 JSON，建议先换目录。"}
          icon={<Radar size={18} />}
          selected={detectedKind !== "sub2api" && summary.json_files > 0}
          disabled={summary.json_files === 0}
          badge="本机处理"
          onClick={() => {
            onSharedSourceChange(sharedSource);
            onNavigate("inspect", sharedSource);
          }}
        />
        <ScenarioCard
          title="适合继续分片"
          description={splitSource ? "发现疑似 Sub2API 样例文件，可直接带入分片页。" : "未识别到 Sub2API 文件，先在互转页生成。"}
          icon={<Scissors size={18} />}
          selected={Boolean(splitSource)}
          disabled={!splitSource}
          badge={splitSource ? "可继续" : "需生成"}
          onClick={() => {
            if (!splitSource) return;
            onSharedSourceChange(splitSource);
            onNavigate("split", splitSource);
          }}
        />
      </div>

      <WorkflowActionBar
        title="预检后的下一步"
        description="把当前来源带到后续页面，不需要重复复制路径。"
        actions={[
          {
            key: "convert",
            label: "用于账号互转",
            description: "带入当前目录",
            icon: <ArrowLeftRight size={15} />,
            tone: "primary",
            disabled: summary.json_files === 0,
            onSelect: () => {
              onSharedSourceChange(sharedSource);
              onNavigate("convert", sharedSource);
            },
          },
          {
            key: "inspect",
            label: "用于 Codex 巡检",
            description: "只传递路径",
            icon: <Radar size={15} />,
            disabled: summary.json_files === 0,
            onSelect: () => {
              onSharedSourceChange(sharedSource);
              onNavigate("inspect", sharedSource);
            },
          },
          {
            key: "split",
            label: "继续分片",
            description: splitSource ? "带入样例文件" : "需要 Sub2API 文件",
            icon: <Scissors size={15} />,
            disabled: !splitSource,
            onSelect: () => {
              if (!splitSource) return;
              onSharedSourceChange(splitSource);
              onNavigate("split", splitSource);
            },
          },
        ]}
      />

      <SampleJsonList samples={summary.samples} />
      <DirectoryDistribution rows={directoryRows} />
    </TaskResultCard>
  );
}

function SampleJsonList({ samples }: { samples: string[] }) {
  if (samples.length === 0) return null;
  return (
    <div className="scan-sample-list" aria-label="样例 JSON 文件">
      <div className="task-section-label">
        <FileJson size={15} />
        样例 JSON
      </div>
      {samples.slice(0, 8).map((path) => {
        const kind = detectJsonKindFromPath(path);
        return (
          <div key={path} className="scan-sample-row">
            <span>{path}</span>
            <strong className={`json-kind-pill ${kind}`}>{detectedKindLabel(kind)}</strong>
          </div>
        );
      })}
    </div>
  );
}

function DirectoryDistribution({ rows }: { rows: Array<[string, number]> }) {
  const [expanded, setExpanded] = useState(false);
  if (rows.length === 0) return null;
  const visibleRows = expanded ? rows : rows.slice(0, 8);
  return (
    <div className="scan-directory-list" aria-label="按目录分布">
      <div className="task-section-label">
        <FolderSearch size={15} />
        按目录分布
      </div>
      {visibleRows.map(([directory, count]) => (
        <div key={directory} className="scan-directory-row">
          <span>{directory}</span>
          <strong>{count} JSON</strong>
        </div>
      ))}
      {rows.length > 8 && (
        <button type="button" className="secondary compact" onClick={() => setExpanded((value) => !value)}>
          {expanded ? "收起目录" : `展开更多目录（${rows.length - 8}）`}
        </button>
      )}
    </div>
  );
}

function topDirectories(byDirectory: Record<string, number>) {
  return Object.entries(byDirectory)
    .sort((left, right) => right[1] - left[1])
    .slice(0, 50);
}

function scanSharedSource(inputPath: string, summary: ScanSummary): SharedSourceState {
  return createSharedSource({
    sourcePath: inputPath,
    origin: "scan",
    sourceKind: "directory",
    detectedKind: detectJsonKindFromScan(summary),
    sourceSummary: {
      jsonFiles: summary.json_files,
      totalFiles: summary.total_files,
      directories: Object.keys(summary.by_directory).length,
      samples: summary.samples,
    },
  });
}

import clsx from "clsx";
import { Play, Radar, RefreshCw } from "lucide-react";
import { TaskRecoveryCard } from "../../components/ui";
import { latestCompletedTask } from "../../lib/tasks";
import type { AppendLog, RunTask, SharedSourceState, TaskSnapshot } from "../../types";
import { AuthSourceDropdown } from "./AuthSourceDropdown";
import { InspectConfig } from "./InspectConfig";
import { InspectMetricsGrid } from "./InspectMetricsGrid";
import { InspectProgressPanel } from "./InspectProgressPanel";
import { InspectResults } from "./InspectResults";
import { useInspectController } from "./useInspectController";

type InspectPageProps = {
  runTask: RunTask;
  busy: boolean;
  appendLog: AppendLog;
  sharedSource?: SharedSourceState | null;
  backendTasks?: TaskSnapshot[];
};

export function InspectPage({ runTask, busy, appendLog, sharedSource, backendTasks }: InspectPageProps) {
  const controller = useInspectController({ runTask, busy, appendLog, sharedSource, backendTasks });
  const { state, metrics } = controller;
  const taskBusy = busy || state.loadingDirectory || state.phase === "inspecting";
  const recoveredTask = latestCompletedTask(backendTasks, ["inspect"]);

  return (
    <div className="inspection-page">
      <section className="method-band">
        <div className="method-pill">
          <Radar size={16} />
          本机巡检
        </div>
        <div className="method-copy">
          <strong>当前方式：本机巡检</strong>
          <span>选择认证来源后会自动解析 Auth Registry，并展示可巡检、禁用、无效和过期摘要；点击开始巡检后才请求 Codex 用量接口。</span>
        </div>
      </section>

      <section className="run-band">
        <div className="run-band-top">
          <div className="status-row">
            <span className={clsx("run-state", state.summary ? "done" : "idle")}>
              <span />
              {controller.runStateText}
            </span>
            <span className="soft-badge">{state.lastRun ? `最近更新 · ${state.lastRun}` : "尚未加载认证来源"}</span>
            <span className="warn-badge">待巡检 {metrics.pending}</span>
          </div>
          <div className="run-actions">
            <AuthSourceDropdown controller={controller} disabled={taskBusy || state.movingToTrash} />
            <button className="secondary" onClick={() => controller.loadAuthSource()} disabled={taskBusy || state.movingToTrash}>
              <RefreshCw size={16} />
              重新加载
            </button>
            <button className="primary" onClick={controller.inspectAccounts} disabled={taskBusy || state.movingToTrash || !state.summary}>
              {busy || state.phase === "inspecting" ? <RefreshCw size={18} className="spin" /> : <Play size={18} />}
              开始本机巡检
            </button>
          </div>
        </div>
        <InspectProgressPanel progress={state.progress} concurrency={state.concurrency} onCancel={controller.cancelCurrentTask} />
      </section>

      <InspectConfig controller={controller} />
      <InspectMetricsGrid controller={controller} />
      <InspectResults controller={controller} appendLog={appendLog} />
      {!state.summary && recoveredTask && <TaskRecoveryCard task={recoveredTask} title="上次 Codex 任务摘要" />}
    </div>
  );
}

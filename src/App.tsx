import { Circle, Github, Radar, RefreshCw } from "lucide-react";
import clsx from "clsx";
import { APP_TABS } from "./app/tabs";
import { AppErrorBoundary } from "./app/AppErrorBoundary";
import { AppRuntimeProvider, useAppRuntime } from "./app/runtime";
import { LogPanel, RecommendedWorkflow } from "./components/ui";
import { ConvertPanel } from "./features/convert/ConvertPanel";
import { InspectPage } from "./features/inspect/InspectPage";
import { SplitPanel } from "./features/split/SplitPanel";
import { openExternal, reloadClient } from "./platform/client";

export function App() {
  return (
    <AppErrorBoundary>
      <AppRuntimeProvider>
        <AppShell />
      </AppRuntimeProvider>
    </AppErrorBoundary>
  );
}

function AppShell() {
  const {
    tab,
    setTab,
    currentTab,
    busy,
    runTask,
    visibleLog,
    appendLog,
    sharedSource,
    setSharedSource,
    navigateWithSource,
    showWorkflow,
    dismissWorkflow,
    sourceLabel,
    sourceKindText,
    backendTasks,
  } = useAppRuntime();

  return (
    <main className="app-shell client-desktop-shell">
      <section className="client-shell" aria-label="Sub2API Forge 桌面工作台">
        <aside className="client-nav" aria-label="功能导航">
          <header className="client-nav-head">
            <span className="client-brand-mark" aria-hidden="true">
              <Radar size={20} />
            </span>
            <div>
              <span>Sub2API Forge</span>
              <strong>本地账号工具箱</strong>
            </div>
          </header>
          <nav className="client-nav-list">
            {APP_TABS.map((item) => (
              <button key={item.id} type="button" className={clsx("client-nav-item", tab === item.id && "active")} onClick={() => setTab(item.id)}>
                <span className="client-nav-icon">{item.icon}</span>
                <span className="client-nav-copy">
                  <strong>{item.shortLabel}</strong>
                  <small>{item.description}</small>
                </span>
              </button>
            ))}
          </nav>

          <section className="client-source-card" title={sharedSource?.sourcePath}>
            <span>当前来源</span>
            <strong>{sourceLabel}</strong>
            <small>{sourceKindText}</small>
          </section>

          <section className="client-runtime-card">
            <span className={clsx("tool-status-pill", busy && "busy")}>
              <Circle size={8} fill="currentColor" />
              {busy ? "任务运行中" : "就绪"}
            </span>
            <p>{busy ? "任务执行期间会锁定重复操作。" : "本地处理，不接入外部管理接口。"}</p>
          </section>

          <div className="client-nav-fill" aria-hidden="true" />
          <footer className="client-nav-tools" aria-label="工具操作">
            <button type="button" title="重新加载" aria-label="重新加载" onClick={reloadClient} disabled={busy}>
              <RefreshCw size={15} />
              <span>刷新</span>
            </button>
            <button type="button" title="GitHub 交互参考项目" aria-label="GitHub 交互参考项目" onClick={() => openExternal("https://github.com/seakee/CPA-Manager-Plus")}>
              <Github size={15} />
              <span>参考</span>
            </button>
          </footer>
        </aside>

        <section className="client-main">
          <header className="client-content-head">
            <div>
              <span>当前工作区</span>
              <h1>{currentTab.label}</h1>
            </div>
            <div className="client-content-meta">
              <span>{sourceKindText}</span>
              <strong title={sharedSource?.sourcePath}>{sourceLabel}</strong>
            </div>
          </header>

          <section className="client-workspace">
            {showWorkflow && <RecommendedWorkflow onNavigate={(nextTab) => setTab(nextTab)} onDismiss={dismissWorkflow} />}
            <div className="workspace-view" hidden={tab !== "inspect"}>
              <InspectPage runTask={runTask} busy={busy} appendLog={appendLog} sharedSource={sharedSource} backendTasks={backendTasks} />
            </div>
            <div className="workspace-view" hidden={tab !== "convert"}>
              <ConvertPanel busy={busy} runTask={runTask} appendLog={appendLog} sharedSource={sharedSource} backendTasks={backendTasks} onSharedSourceChange={setSharedSource} onNavigate={navigateWithSource} />
            </div>
            <div className="workspace-view" hidden={tab !== "split"}>
              <SplitPanel busy={busy} runTask={runTask} sharedSource={sharedSource} backendTasks={backendTasks} onSharedSourceChange={setSharedSource} onNavigate={navigateWithSource} />
            </div>
          </section>

          <LogPanel log={visibleLog} scopeLabel={currentTab.label} />
        </section>
      </section>
    </main>
  );
}

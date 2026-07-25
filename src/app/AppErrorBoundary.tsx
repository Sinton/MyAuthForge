import { Component, type ErrorInfo, type ReactNode } from "react";
import { reloadClient } from "../platform/client";

type AppErrorBoundaryProps = {
  children: ReactNode;
};

type AppErrorBoundaryState = {
  error: Error | null;
};

export class AppErrorBoundary extends Component<AppErrorBoundaryProps, AppErrorBoundaryState> {
  state: AppErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: Error): AppErrorBoundaryState {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error("Sub2API Forge UI crashed", error, info.componentStack);
  }

  render() {
    if (!this.state.error) return this.props.children;
    return (
      <main className="app-shell client-desktop-shell">
        <section className="client-shell app-fatal-error" role="alert">
          <div>
            <span>界面异常</span>
            <h1>Sub2API Forge 无法继续显示</h1>
            <p>{this.state.error.message || "发生了未处理的界面错误。"}</p>
            <button type="button" className="primary" onClick={reloadClient}>
              重新加载工具
            </button>
          </div>
        </section>
      </main>
    );
  }
}

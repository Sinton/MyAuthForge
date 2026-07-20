import { Settings2 } from "lucide-react";
import { ConfigCell, Field } from "../../components/ui";
import { AuthSourceDropdown } from "./AuthSourceDropdown";
import type { InspectController } from "./useInspectController";

type InspectConfigProps = {
  controller: InspectController;
};

export function InspectConfig({ controller }: InspectConfigProps) {
  const { state } = controller;
  const networkOutlet = state.proxy.trim() || "直连/系统网络";
  const isFileSource = controller.sourceKind === "file";

  return (
    <section className="config-band">
      <div className="section-heading">
        <h2>当前巡检配置</h2>
        <button className="secondary compact" onClick={controller.toggleConfig}>
          <Settings2 size={16} />
          {state.configOpen ? "收起配置" : "编辑配置"}
        </button>
      </div>
      {state.configOpen ? (
        <div className="config-editor">
          <Field
            label="认证来源路径"
            value={state.inputPath}
            onChange={controller.setInputPath}
            browseControl={<AuthSourceDropdown controller={controller} disabled={state.loadingDirectory || state.movingToTrash} />}
            description="可选择认证文件夹，也可选择单个 .json 认证文件。"
          />
          <div className="grid three">
            <Field
              label="巡检代理"
              value={state.proxy}
              onChange={controller.setProxy}
              placeholder="留空则使用直连/系统网络"
              description="Clash Verge 可填写 HTTP/Mixed 端口，例如 http://127.0.0.1:7890"
            />
            <label className="field">
              <span>探测并发</span>
              <input
                value={state.concurrency}
                type="number"
                min={1}
                max={64}
                onChange={(event) => controller.setConcurrency(Number(event.target.value))}
              />
            </label>
            <label className="field">
              <span>禁用阈值 %</span>
              <input
                value={state.threshold}
                type="number"
                min={1}
                max={100}
                onChange={(event) => controller.setThreshold(Number(event.target.value))}
              />
            </label>
          </div>
          <div className="options">
            <label className={isFileSource ? "muted-option" : undefined}>
              <input
                type="checkbox"
                checked={state.recursive}
                disabled={isFileSource}
                onChange={(event) => controller.setRecursive(event.target.checked)}
              />{" "}
              递归扫描目录
            </label>
            {isFileSource && <small className="field-description">单个 JSON 文件无需递归扫描。</small>}
          </div>
        </div>
      ) : (
        <div className="config-grid">
          <ConfigCell label="禁用阈值" value={`${state.threshold}%`} />
          <ConfigCell label="抽样数" value="全部" detail={`认证文件：${state.summary?.total ?? 0} 个`} />
          <ConfigCell label="自动处理策略" value="什么都不做" />
          <ConfigCell label="探测并发" value={state.concurrency} detail="请求超时（ms）：15000" />
          <ConfigCell label="认证来源" value={isFileSource ? "JSON 文件" : "文件夹"} />
          <ConfigCell label="网络出口" value={networkOutlet} detail="仅影响本机巡检请求" />
        </div>
      )}
    </section>
  );
}

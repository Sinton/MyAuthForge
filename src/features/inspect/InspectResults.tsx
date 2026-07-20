import { ListFilter, Trash2 } from "lucide-react";
import clsx from "clsx";
import { FilterButton } from "../../components/ui";
import { recommendationFor } from "../../lib/inspectRules";
import type { AppendLog, InspectResult } from "../../types";
import type { InspectController } from "./useInspectController";
import { InspectTable } from "./InspectTable";

type InspectResultsProps = {
  controller: InspectController;
  appendLog: AppendLog;
};

export function InspectResults({ controller, appendLog }: InspectResultsProps) {
  const { state, metrics, sorted, filtered, paged, currentPage, totalPages } = controller;
  const summary = state.summary;
  const isInspecting = state.phase === "inspecting";
  const isLoadingRegistry = state.loadingDirectory;
  const hasLoadedRegistry = (state.phase === "loaded" || isInspecting || isLoadingRegistry) && summary !== null;
  const hasInspectionResults = state.phase === "inspected" && summary !== null;
  const reloginItems = sorted.filter((item) => recommendationFor(item).key === "relogin");
  const deleteItems = sorted.filter((item) => recommendationFor(item).key === "delete");

  return (
    <section className="results-band">
      <div className="results-head">
        <div>
          <h2>{isInspecting ? "巡检进行中" : isLoadingRegistry ? "认证来源加载中" : hasLoadedRegistry ? "认证来源已加载" : "巡检结果"}</h2>
          <p>
            {isInspecting
              ? "后端正在分批巡检账号；完成后再生成完整结果列表。"
              : isLoadingRegistry
                ? "后端正在分批解析本地认证文件；页面只更新进度和统计，不渲染大列表。"
              : hasLoadedRegistry
                ? "已完成本地 Auth Registry 解析；点击开始本机巡检后再生成巡检结果列表。"
                : "汇总账号状态、失效错误和下一步建议动作，支持批量执行或逐条手动处理。"}
          </p>
        </div>
        {hasInspectionResults && (
          <div className="batch-actions">
            <button
              className={clsx("batch-action-button", reloginItems.length > 0 ? "danger" : "muted")}
              disabled={state.movingToTrash || reloginItems.length === 0}
              onClick={() => controller.moveItemsToTrash(reloginItems, "删除需重新登录账号")}
            >
              <Trash2 size={16} />
              删除需重新登录账号 {metrics.relogin}
            </button>
            <button
              className={clsx("batch-action-button", deleteItems.length > 0 ? "danger" : "muted")}
              disabled={state.movingToTrash || deleteItems.length === 0}
              onClick={() => controller.moveItemsToTrash(deleteItems, "执行建议删除操作")}
            >
              {deleteItems.length > 0 ? "执行建议操作" : "无可执行建议"}
            </button>
          </div>
        )}
      </div>

      {hasInspectionResults && (
        <div className="filter-row">
          <div className="filter-group">
            <span className="filter-label">处理状态</span>
            {controller.processOptions.map((item) => (
              <FilterButton key={item.id} active={state.processFilter === item.id} onClick={() => controller.setProcessFilter(item.id)} label={item.label} count={item.count} />
            ))}
          </div>
          <div className="filter-group">
            <span className="filter-label">建议动作</span>
            {controller.actionOptions.map((item) => (
              <FilterButton key={item.id} active={state.actionFilter === item.id} onClick={() => controller.setActionFilter(item.id)} label={item.label} count={item.count} />
            ))}
          </div>
        </div>
      )}

      {hasInspectionResults ? (
        <>
          <InspectTable
            items={paged}
            movingToTrash={state.movingToTrash}
            appendLog={appendLog}
            moveItemsToTrash={(items: InspectResult[], label: string) => controller.moveItemsToTrash(items, label)}
          />
          <PaginationBar
            total={filtered.length}
            page={currentPage}
            totalPages={totalPages}
            pageSize={state.pageSize}
            onPageChange={controller.setPage}
            onPageSizeChange={controller.setPageSize}
          />
        </>
      ) : hasLoadedRegistry ? (
        <div className="registry-loaded-state">
          <ListFilter size={30} />
          <strong>{isInspecting ? "本机巡检正在分批执行" : isLoadingRegistry ? "本地 Auth Registry 正在加载" : "本地 Auth Registry 已加载"}</strong>
          <span>
            {state.progress?.message ?? `已读取 ${summary?.total ?? 0} 个认证文件，可巡检 ${metrics.pending} 个；当前不会渲染账号卡片列表，避免大目录一次性卡住页面。`}
          </span>
          {!isInspecting && (
            <button className="primary" onClick={() => controller.inspectAccounts()} disabled={state.loadingDirectory || state.movingToTrash}>
              开始本机巡检
            </button>
          )}
        </div>
      ) : (
        <div className="empty-state">
          <ListFilter size={30} />
          <strong>等待认证来源</strong>
          <span>选择文件夹或单个 JSON 文件后会自动加载账号文件；随后再开始本机巡检。</span>
        </div>
      )}
    </section>
  );
}

function PaginationBar({
  total,
  page,
  totalPages,
  pageSize,
  onPageChange,
  onPageSizeChange,
}: {
  total: number;
  page: number;
  totalPages: number;
  pageSize: number;
  onPageChange: (page: number) => void;
  onPageSizeChange: (size: number) => void;
}) {
  const start = total === 0 ? 0 : (page - 1) * pageSize + 1;
  const end = Math.min(total, page * pageSize);
  return (
    <div className="pagination-bar">
      <span>
        显示 {start}-{end} / {total}
      </span>
      <div className="pagination-actions">
        <label>
          每页
          <select value={pageSize} onChange={(event) => onPageSizeChange(Number(event.currentTarget.value))}>
            <option value={25}>25</option>
            <option value={50}>50</option>
            <option value={100}>100</option>
          </select>
        </label>
        <button onClick={() => onPageChange(1)} disabled={page <= 1}>
          首页
        </button>
        <button onClick={() => onPageChange(page - 1)} disabled={page <= 1}>
          上一页
        </button>
        <strong>
          {page} / {totalPages}
        </strong>
        <button onClick={() => onPageChange(page + 1)} disabled={page >= totalPages}>
          下一页
        </button>
        <button onClick={() => onPageChange(totalPages)} disabled={page >= totalPages}>
          末页
        </button>
      </div>
    </div>
  );
}

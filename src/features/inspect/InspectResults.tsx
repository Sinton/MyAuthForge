import { ListFilter, Trash2 } from "lucide-react";
import clsx from "clsx";
import { useState } from "react";
import { DropdownButton, FilterButton } from "../../components/ui";
import { recommendationFor } from "../../lib/inspectRules";
import type { AppendLog, InspectBulkPreview, InspectResult } from "../../types";
import { InspectBulkConfirmDialog } from "./InspectBulkConfirmDialog";
import type { InspectController } from "./useInspectController";
import { InspectTable } from "./InspectTable";

type InspectResultsProps = {
  controller: InspectController;
  appendLog: AppendLog;
};

export function InspectResults({ controller, appendLog }: InspectResultsProps) {
  const [bulkPreview, setBulkPreview] = useState<{ preview: InspectBulkPreview; label: string } | null>(null);
  const [previewingAction, setPreviewingAction] = useState<"relogin" | "delete" | null>(null);
  const { state, metrics, sorted, paged, filteredTotal, currentPage, totalPages, serverPaged } = controller;
  const summary = state.summary;
  const isInspecting = state.phase === "inspecting";
  const isLoadingRegistry = state.loadingDirectory;
  const hasLoadedRegistry = (state.phase === "loaded" || isInspecting || isLoadingRegistry) && summary !== null;
  const hasInspectionResults = state.phase === "inspected" && summary !== null;
  const bulkSource = serverPaged ? paged : sorted;
  const reloginItems = bulkSource.filter((item) => recommendationFor(item).key === "relogin");
  const deleteItems = bulkSource.filter((item) => recommendationFor(item).key === "delete");
  const bulkLabel = serverPaged ? "本页" : "";

  const openBulkPreview = async (action: "relogin" | "delete", label: string) => {
    setPreviewingAction(action);
    const preview = await controller.previewBulkMove(action);
    setPreviewingAction(null);
    if (!preview) return;
    if (preview.movable_files === 0) {
      appendLog(`${label}：没有可移动的认证 JSON 文件。`, "warning", preview, "inspect");
      return;
    }
    setBulkPreview({ preview, label });
  };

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
            {state.resultReadOnly && <span className="result-readonly-badge">恢复结果 · 只读</span>}
            <button
              className={clsx("batch-action-button", reloginItems.length > 0 ? "danger" : "muted")}
              disabled={state.resultReadOnly || state.movingToTrash || reloginItems.length === 0}
              onClick={() => controller.moveItemsToTrash(reloginItems, `移动${bulkLabel}需重新登录账号`)}
            >
              <Trash2 size={16} />
              移动{bulkLabel}需重新登录账号 {serverPaged ? reloginItems.length : metrics.relogin}
            </button>
            <button
              className={clsx("batch-action-button", deleteItems.length > 0 ? "danger" : "muted")}
              disabled={state.resultReadOnly || state.movingToTrash || deleteItems.length === 0}
              onClick={() => controller.moveItemsToTrash(deleteItems, `移动${bulkLabel}建议删除账号`)}
            >
              {deleteItems.length > 0 ? `移动${bulkLabel}建议删除 ${deleteItems.length}` : "本页无建议删除"}
            </button>
            {serverPaged && (
              <DropdownButton
                label={previewingAction ? "正在计算范围…" : "全部结果操作"}
                icon={<Trash2 size={16} />}
                disabled={state.resultReadOnly || state.movingToTrash || previewingAction !== null}
                items={[
                  {
                    key: "all-relogin",
                    label: `移动全部需重新登录账号 (${metrics.relogin})`,
                    description: "先由后端计算精确文件数，再二次确认",
                    tone: "danger",
                    disabled: metrics.relogin === 0,
                    onSelect: () => openBulkPreview("relogin", "移动全部需重新登录账号"),
                  },
                  {
                    key: "all-delete",
                    label: `移动全部建议删除账号 (${metrics.delete})`,
                    description: "只处理本次巡检中明确建议删除的结果",
                    tone: "danger",
                    disabled: metrics.delete === 0,
                    onSelect: () => openBulkPreview("delete", "移动全部建议删除账号"),
                  },
                ]}
              />
            )}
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
          {state.resultReadOnly && (
            <div className="result-recovery-notice">这是 WebView 刷新后恢复的短期分页结果。认证来源路径未恢复，因此文件操作已禁用。</div>
          )}
          {state.resultRecoveryError && (
            <div className="result-recovery-error" role="alert">
              <div>
                <strong>巡检结果读取失败</strong>
                <span>{state.resultRecoveryError}</span>
              </div>
              <button onClick={controller.retryResultRecovery}>重试读取</button>
            </div>
          )}
          {state.recoveringResults && paged.length === 0 ? (
            <div className="result-recovery-loading">正在读取第 {currentPage} 页巡检结果…</div>
          ) : (
            <InspectTable
              items={paged}
              movingToTrash={state.movingToTrash}
              readOnly={state.resultReadOnly}
              appendLog={appendLog}
              moveItemsToTrash={(items: InspectResult[], label: string) => controller.moveItemsToTrash(items, label)}
            />
          )}
          {!state.resultRecoveryError && (
            <PaginationBar
              total={filteredTotal}
              page={currentPage}
              totalPages={totalPages}
              pageSize={state.pageSize}
              disabled={state.recoveringResults}
              onPageChange={controller.setPage}
              onPageSizeChange={controller.setPageSize}
            />
          )}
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
      <InspectBulkConfirmDialog
        preview={bulkPreview?.preview ?? null}
        label={bulkPreview?.label ?? "批量移动认证文件"}
        busy={state.movingToTrash}
        onCancel={() => setBulkPreview(null)}
        onConfirm={() => {
          if (!bulkPreview) return;
          void controller.moveBulkSelectionToTrash(bulkPreview.preview, bulkPreview.label).finally(() => setBulkPreview(null));
        }}
      />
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
  disabled = false,
}: {
  total: number;
  page: number;
  totalPages: number;
  pageSize: number;
  onPageChange: (page: number) => void;
  onPageSizeChange: (size: number) => void;
  disabled?: boolean;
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
          <select disabled={disabled} value={pageSize} onChange={(event) => onPageSizeChange(Number(event.currentTarget.value))}>
            <option value={25}>25</option>
            <option value={50}>50</option>
            <option value={100}>100</option>
          </select>
        </label>
        <button onClick={() => onPageChange(1)} disabled={disabled || page <= 1}>
          首页
        </button>
        <button onClick={() => onPageChange(page - 1)} disabled={disabled || page <= 1}>
          上一页
        </button>
        <strong>
          {page} / {totalPages}
        </strong>
        <button onClick={() => onPageChange(page + 1)} disabled={disabled || page >= totalPages}>
          下一页
        </button>
        <button onClick={() => onPageChange(totalPages)} disabled={disabled || page >= totalPages}>
          末页
        </button>
      </div>
    </div>
  );
}

import { useCallback, type Dispatch } from "react";
import { moveAuthFilesToTrash } from "../../api/auth";
import { moveInspectResultsToTrash, previewInspectBulkMove } from "../../api/inspection";
import { trashDirForInput } from "../../lib/path";
import type { AppendLog, InspectBulkPreview, InspectResult } from "../../types";
import { errorToInspectLogDetail } from "./inspectLogging";
import type { InspectAction, InspectState } from "./inspectState";

type InspectTrashActionsOptions = {
  state: InspectState;
  dispatch: Dispatch<InspectAction>;
  appendLog: AppendLog;
  loadAuthSource: (path?: string) => Promise<void>;
};

export function useInspectTrashActions({ state, dispatch, appendLog, loadAuthSource }: InspectTrashActionsOptions) {
  const moveItemsToTrash = useCallback(
    async (items: InspectResult[], label: string) => {
      const paths = Array.from(
        new Set(items.map((item) => item.path).filter((path) => path.toLowerCase().endsWith(".json"))),
      );
      if (paths.length === 0) {
        appendLog(`${label}：没有可移动的认证 JSON 文件。`, "warning", { requested: items.length }, "inspect");
        return;
      }

      dispatch({ type: "moveStarted" });
      try {
        const result = await moveAuthFilesToTrash({
          paths,
          trash_dir: trashDirForInput(state.inputPath),
        });
        appendLog(
          `${label}：已移动 ${result.moved} 个到废纸箱；跳过 ${result.skipped} 个。`,
          "success",
          result,
          "inspect",
        );
        await loadAuthSource();
      } catch (error) {
        appendLog(
          `${label}失败：${error instanceof Error ? error.message : String(error)}`,
          "error",
          errorToInspectLogDetail(error, { paths }),
          "inspect",
        );
      } finally {
        dispatch({ type: "moveFinished" });
      }
    },
    [appendLog, dispatch, loadAuthSource, state.inputPath],
  );

  const previewBulkMove = useCallback(
    async (actionFilter: "relogin" | "delete") => {
      if (!state.resultCacheTaskId || state.resultReadOnly) return null;
      try {
        return await previewInspectBulkMove({
          task_id: state.resultCacheTaskId,
          process_filter: "all",
          action_filter: actionFilter,
        });
      } catch (error) {
        appendLog(
          "预览全部巡检结果失败",
          "error",
          errorToInspectLogDetail(error, { action_filter: actionFilter }),
          "inspect",
        );
        return null;
      }
    },
    [appendLog, state.resultCacheTaskId, state.resultReadOnly],
  );

  const moveBulkSelectionToTrash = useCallback(
    async (preview: InspectBulkPreview, label: string) => {
      if (!state.resultCacheTaskId || state.resultReadOnly) return;
      dispatch({ type: "moveStarted" });
      try {
        const result = await moveInspectResultsToTrash({
          task_id: preview.task_id,
          process_filter: preview.process_filter,
          action_filter: preview.action_filter,
          trash_dir: trashDirForInput(state.inputPath),
          expected_count: preview.movable_files,
          selection_token: preview.selection_token,
        });
        appendLog(
          `${label}：已移动 ${result.moved} 个到废纸箱；跳过 ${result.skipped} 个。`,
          "success",
          result,
          "inspect",
        );
        await loadAuthSource();
      } catch (error) {
        appendLog(
          `${label}失败`,
          "error",
          errorToInspectLogDetail(error, {
            task_id: preview.task_id,
            action_filter: preview.action_filter,
          }),
          "inspect",
        );
      } finally {
        dispatch({ type: "moveFinished" });
      }
    },
    [appendLog, dispatch, loadAuthSource, state.inputPath, state.resultCacheTaskId, state.resultReadOnly],
  );

  return { moveItemsToTrash, previewBulkMove, moveBulkSelectionToTrash };
}

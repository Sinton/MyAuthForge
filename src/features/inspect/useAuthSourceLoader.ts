import { useCallback, type Dispatch, type MutableRefObject } from "react";
import { selectDirectory, selectJsonFile } from "../../api/dialog";
import { isTaskCancelledError } from "../../api/errors";
import { listenAuthRegistryProgress, loadAuthDirectory } from "../../api/tauri";
import type { AppendLog } from "../../types";
import {
  authRegistryLogDetail,
  countReadyForInspection,
  errorToInspectLogDetail,
} from "./inspectLogging";
import {
  AUTH_REGISTRY_BATCH_SIZE,
  createInspectTaskId,
  createProgressHandler,
} from "./inspectProgress";
import { authSourceKind, type InspectAction, type InspectState } from "./inspectState";

type AuthSourceLoaderOptions = {
  state: InspectState;
  dispatch: Dispatch<InspectAction>;
  appendLog: AppendLog;
  currentTaskIdRef: MutableRefObject<string>;
  resetRecoveredTask: () => void;
};

export function useAuthSourceLoader({
  state,
  dispatch,
  appendLog,
  currentTaskIdRef,
  resetRecoveredTask,
}: AuthSourceLoaderOptions) {
  const loadAuthSource = useCallback(
    async (path = state.inputPath) => {
      if (!path.trim()) return;
      const kind = authSourceKind(path);
      const recursive = kind === "directory" && state.recursive;
      const sourceLabel = kind === "file" ? "认证文件" : "认证文件夹";
      const taskId = createInspectTaskId("auth");
      currentTaskIdRef.current = taskId;
      resetRecoveredTask();
      dispatch({ type: "loadStarted" });
      appendLog(`加载${sourceLabel}：${path}`, "info", { path, recursive, source_kind: kind }, "inspect");
      const progressHandler = createProgressHandler(taskId, "auth-registry", (progress) =>
        dispatch({ type: "progressUpdated", progress }),
      );
      let unlisten: () => void = () => {};
      try {
        unlisten = await listenAuthRegistryProgress((event) => {
          if (event.task_id !== currentTaskIdRef.current) return;
          progressHandler.push(event);
        });
        const summary = await loadAuthDirectory({
          input_path: path,
          recursive,
          task_id: taskId,
          batch_size: AUTH_REGISTRY_BATCH_SIZE,
        });
        dispatch({ type: "loadSucceeded", summary, lastRun: new Date().toLocaleTimeString() });
        appendLog(
          `已加载本地 Auth Registry：${summary.total} 个；可巡检 ${countReadyForInspection(summary)} 个。`,
          "success",
          authRegistryLogDetail(summary),
          "inspect",
        );
      } catch (error) {
        dispatch({ type: "loadFailed" });
        const cancelled = isTaskCancelledError(error);
        appendLog(
          cancelled ? "认证来源加载已取消" : `加载失败：${error instanceof Error ? error.message : String(error)}`,
          cancelled ? "warning" : "error",
          errorToInspectLogDetail(error, { path }),
          "inspect",
        );
      } finally {
        progressHandler.dispose();
        unlisten();
        if (currentTaskIdRef.current === taskId) currentTaskIdRef.current = "";
      }
    },
    [appendLog, currentTaskIdRef, dispatch, resetRecoveredTask, state.inputPath, state.recursive],
  );

  const pickAuthSourceDirectory = useCallback(async () => {
    const selected = await selectDirectory();
    if (!selected) return;
    dispatch({ type: "setInputPath", value: selected });
    await loadAuthSource(selected);
  }, [dispatch, loadAuthSource]);

  const pickJsonFile = useCallback(async () => {
    const selected = await selectJsonFile();
    if (!selected) return;
    dispatch({ type: "setInputPath", value: selected });
    await loadAuthSource(selected);
  }, [dispatch, loadAuthSource]);

  return { loadAuthSource, pickAuthSourceDirectory, pickJsonFile };
}

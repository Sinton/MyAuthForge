import { useCallback, useEffect, useRef, type Dispatch, type MutableRefObject } from "react";
import { latestActiveTask, latestCompletedTask, taskSnapshotToProgress } from "../../lib/tasks";
import type { AppendLog, TaskSnapshot } from "../../types";
import { formatTaskTime, inspectSummaryFromTask } from "./inspectRecovery";
import type { InspectAction } from "./inspectState";

type InspectTaskRecoveryOptions = {
  backendTasks?: TaskSnapshot[];
  currentTaskIdRef: MutableRefObject<string>;
  dispatch: Dispatch<InspectAction>;
  appendLog: AppendLog;
};

export function useInspectTaskRecovery({ backendTasks, currentTaskIdRef, dispatch, appendLog }: InspectTaskRecoveryOptions) {
  const recoveredTaskIdRef = useRef("");
  const handledCompletedTaskRef = useRef("");

  useEffect(() => {
    const currentTask = currentTaskIdRef.current
      ? backendTasks?.find((task) => task.task_id === currentTaskIdRef.current)
      : null;
    if (currentTask && (currentTask.status === "running" || currentTask.status === "cancelling")) {
      dispatch({
        type: "progressUpdated",
        progress: {
          ...taskSnapshotToProgress(currentTask),
          kind: currentTask.kind === "auth_registry" ? "auth-registry" : "inspect",
        },
      });
      return;
    }
    if (currentTaskIdRef.current && !recoveredTaskIdRef.current) return;
    const task = latestActiveTask(backendTasks, ["auth_registry", "inspect"]);
    if (task) {
      currentTaskIdRef.current = task.task_id;
      recoveredTaskIdRef.current = task.task_id;
      const progress = {
        ...taskSnapshotToProgress(task),
        kind: task.kind === "auth_registry" ? ("auth-registry" as const) : ("inspect" as const),
      };
      if (task.kind === "auth_registry") dispatch({ type: "loadStarted" });
      else dispatch({ type: "inspectStarted", progress });
      dispatch({ type: "progressUpdated", progress });
      return;
    }

    const recoveredTaskId = recoveredTaskIdRef.current;
    const terminal = recoveredTaskId ? backendTasks?.find((item) => item.task_id === recoveredTaskId) : null;
    if (terminal && terminal.status !== "running" && terminal.status !== "cancelling") {
      currentTaskIdRef.current = "";
      recoveredTaskIdRef.current = "";
      handledCompletedTaskRef.current = terminal.task_id;
      if (terminal.status === "completed" && terminal.kind === "inspect") {
        dispatch({
          type: "restoreAvailable",
          taskId: terminal.task_id,
          summary: inspectSummaryFromTask(terminal),
          lastRun: formatTaskTime(terminal.updated_at),
          readOnly: true,
        });
        appendLog("后台巡检已完成，正在恢复分页结果。", "success", terminal.outcome?.summary, "inspect");
        return;
      }
      if (terminal.kind === "auth_registry") dispatch({ type: "loadFailed" });
      else dispatch({ type: "inspectFailed" });
      appendLog(terminal.message, terminal.status === "failed" ? "error" : "warning", terminal, "inspect");
      return;
    }

    const completed = latestCompletedTask(backendTasks, ["inspect"]);
    if (!completed || handledCompletedTaskRef.current === completed.task_id) return;
    handledCompletedTaskRef.current = completed.task_id;
    dispatch({
      type: "restoreAvailable",
      taskId: completed.task_id,
      summary: inspectSummaryFromTask(completed),
      lastRun: formatTaskTime(completed.updated_at),
      readOnly: true,
    });
    appendLog("已发现可恢复的巡检任务，正在按页读取结果。", "info", completed.outcome?.summary, "inspect");
  }, [appendLog, backendTasks, currentTaskIdRef, dispatch]);

  const resetRecoveredTask = useCallback(() => {
    recoveredTaskIdRef.current = "";
  }, []);
  const markCompletedTaskHandled = useCallback((taskId: string) => {
    handledCompletedTaskRef.current = taskId;
  }, []);

  return { resetRecoveredTask, markCompletedTaskHandled };
}

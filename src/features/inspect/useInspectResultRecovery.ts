import { useEffect, useRef, type Dispatch } from "react";
import { getInspectResultPage } from "../../api/inspection";
import type { AppendLog } from "../../types";
import type { InspectAction, InspectState } from "./inspectState";

type InspectResultRecoveryOptions = {
  state: InspectState;
  dispatch: Dispatch<InspectAction>;
  appendLog: AppendLog;
};

export function useInspectResultRecovery({ state, dispatch, appendLog }: InspectResultRecoveryOptions) {
  const requestRef = useRef(0);

  useEffect(() => {
    if (!state.resultCacheTaskId) return;
    const requestId = ++requestRef.current;
    dispatch({ type: "restorePageStarted" });
    void getInspectResultPage({
      task_id: state.resultCacheTaskId,
      page: state.page,
      page_size: state.pageSize,
      process_filter: state.processFilter,
      action_filter: state.actionFilter,
    })
      .then((page) => {
        if (requestId === requestRef.current) dispatch({ type: "restorePageSucceeded", page });
      })
      .catch((error) => {
        if (requestId !== requestRef.current) return;
        const message = error instanceof Error ? error.message : String(error);
        dispatch({ type: "restorePageFailed", message });
        appendLog("恢复巡检分页结果失败", "error", { task_id: state.resultCacheTaskId, error: message }, "inspect");
      });
  }, [
    appendLog,
    dispatch,
    state.actionFilter,
    state.page,
    state.pageSize,
    state.processFilter,
    state.resultCacheTaskId,
    state.resultRecoveryRevision,
  ]);
}

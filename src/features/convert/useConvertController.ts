import type {
  AppendLog,
  RunTask,
  SharedSourceSetter,
  SharedSourceState,
  TaskSnapshot,
} from "../../types";
import { useConvertDraft } from "./useConvertDraft";
import { useConvertExecution } from "./useConvertExecution";
import { useConvertSourcePreview } from "./useConvertSourcePreview";

export type { ActiveConvertProgress } from "./useConvertExecution";

type UseConvertControllerOptions = {
  busy: boolean;
  runTask: RunTask;
  appendLog: AppendLog;
  sharedSource?: SharedSourceState | null;
  backendTasks?: TaskSnapshot[];
  onSharedSourceChange: SharedSourceSetter;
};

export function useConvertController({
  busy,
  runTask,
  appendLog,
  sharedSource,
  backendTasks,
  onSharedSourceChange,
}: UseConvertControllerOptions) {
  const draft = useConvertDraft({ sharedSource, onSharedSourceChange });
  const sourcePreview = useConvertSourcePreview(draft);
  const execution = useConvertExecution({
    busy,
    runTask,
    appendLog,
    backendTasks,
    draft,
    sourcePreview: sourcePreview.summary,
  });

  return {
    mode: draft.mode,
    sourceMode: draft.sourceMode,
    inputSources: draft.inputSources,
    outputPreferences: draft.outputPreferences,
    jsonContent: draft.jsonContent,
    recursive: draft.recursive,
    result: execution.result,
    errorMessage: execution.errorMessage,
    sourcePreview: sourcePreview.summary,
    sourcePreviewLoading: sourcePreview.loading,
    sourcePreviewError: sourcePreview.error,
    overwriteSummary: execution.overwriteSummary,
    largeOutputPreflight: execution.largeOutputPreflight,
    activeSourceIssue: draft.activeSourceIssue,
    sourceReady: draft.sourceReady,
    detectedKind: draft.detectedKind,
    recommendedMode: draft.recommendedMode,
    reverseBatchIssue: draft.reverseBatchIssue,
    outputIssue: draft.outputIssue,
    visibleTaskProgress: execution.visibleTaskProgress,
    actions: {
      ...draft.actions,
      ...execution.actions,
    },
  };
}

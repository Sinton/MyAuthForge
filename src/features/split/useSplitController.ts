import type {
  RunTask,
  SharedSourceSetter,
  SharedSourceState,
  TaskSnapshot,
} from "../../types";
import { useSplitDraft } from "./useSplitDraft";
import { useSplitExecution } from "./useSplitExecution";

type UseSplitControllerOptions = {
  busy: boolean;
  runTask: RunTask;
  sharedSource?: SharedSourceState | null;
  backendTasks?: TaskSnapshot[];
  onSharedSourceChange: SharedSourceSetter;
};

export function useSplitController(options: UseSplitControllerOptions) {
  const draft = useSplitDraft({
    sharedSource: options.sharedSource,
    onSharedSourceChange: options.onSharedSourceChange,
  });
  const execution = useSplitExecution({
    busy: options.busy,
    runTask: options.runTask,
    backendTasks: options.backendTasks,
    onSharedSourceChange: options.onSharedSourceChange,
    draft,
  });

  return {
    sourceMode: draft.sourceMode,
    inputPath: draft.inputPath,
    jsonContent: draft.jsonContent,
    prefix: draft.prefix,
    chunkSize: draft.chunkSize,
    sourceReady: draft.sourceReady,
    detectedKind: draft.detectedKind,
    validationIssue: draft.validationIssue,
    canExecute: draft.canExecute,
    sourceNotice: draft.sourceNotice,
    preview: execution.preview,
    summary: execution.summary,
    errorMessage: execution.errorMessage,
    overwriteSummary: execution.overwriteSummary,
    visibleTaskProgress: execution.visibleTaskProgress,
    actions: {
      ...draft.actions,
      ...execution.actions,
    },
  };
}

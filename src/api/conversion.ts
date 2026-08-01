import type {
  ConvertRequest,
  ConvertSummary,
  OutputConflictRequest,
  OutputConflictSummary,
  PreviewSub2apiRequest,
  ReverseRequest,
  ReverseSummary,
  SplitRequest,
  SplitSummary,
  Sub2apiPreviewSummary,
} from "../types";
import { invokeCommand } from "./bridge";
import { TAURI_COMMAND } from "./protocol";

export function convertToSub2api(request: ConvertRequest) {
  return invokeCommand<ConvertSummary>(TAURI_COMMAND.convertToSub2api, { request });
}

export function checkOutputConflicts(request: OutputConflictRequest) {
  return invokeCommand<OutputConflictSummary>(TAURI_COMMAND.checkOutputConflicts, { request });
}

export function sub2apiToCpa(request: ReverseRequest) {
  return invokeCommand<ReverseSummary>(TAURI_COMMAND.sub2apiToCpa, { request });
}

export function splitSub2api(request: SplitRequest) {
  return invokeCommand<SplitSummary>(TAURI_COMMAND.splitSub2api, { request });
}

export function previewSub2api(request: PreviewSub2apiRequest) {
  return invokeCommand<Sub2apiPreviewSummary>(TAURI_COMMAND.previewSub2api, { request });
}

import { useEffect, useMemo, useRef, useState } from "react";
import { selectJsonFile } from "../../api/dialog";
import { MAX_CHUNK_SIZE } from "../../lib/constants";
import { createSharedSource, detectJsonKindFromContent, detectJsonKindFromPath } from "../../lib/workflow";
import type { SharedSourceSetter, SharedSourceState } from "../../types";
import {
  deriveSplitOutputPrefix,
  validateChunkSize,
  type SplitDraft,
  type SplitSourceMode,
} from "./splitModel";

type UseSplitDraftOptions = {
  sharedSource?: SharedSourceState | null;
  onSharedSourceChange: SharedSourceSetter;
};

export type SplitDraftController = ReturnType<typeof useSplitDraft>;

export function useSplitDraft({ sharedSource, onSharedSourceChange }: UseSplitDraftOptions) {
  const [sourceMode, setSourceMode] = useState<SplitSourceMode>("path");
  const [inputPath, setInputPath] = useState("");
  const [jsonContent, setJsonContent] = useState("");
  const [prefix, setPrefix] = useState("");
  const [chunkSize, setChunkSize] = useState(MAX_CHUNK_SIZE);
  const [revision, setRevision] = useState(0);
  const prefixEditedRef = useRef(false);

  const draft: SplitDraft = { sourceMode, inputPath, jsonContent, prefix, chunkSize };
  const hasPath = inputPath.trim().length > 0;
  const hasInline = jsonContent.trim().length > 0;
  const sourceReady = sourceMode === "path" ? hasPath : hasInline;
  const detectedKind = sourceMode === "inline" ? detectJsonKindFromContent(jsonContent) : detectJsonKindFromPath(inputPath);
  const validationIssue = useMemo(() => validateChunkSize(chunkSize), [chunkSize]);
  const canExecute = sourceReady && !validationIssue;
  const sourceNotice = useMemo(() => {
    if (sourceMode === "path" && hasInline) return "当前选择“文件来源”，粘贴 JSON 会被忽略。";
    if (sourceMode === "inline" && hasPath) return "当前选择“粘贴 JSON”，文件路径会被忽略。";
    return "";
  }, [hasInline, hasPath, sourceMode]);

  const markChanged = () => setRevision((value) => value + 1);

  const applyPathSource = (value: string) => {
    setInputPath(value);
    setSourceMode("path");
    if (!prefixEditedRef.current) setPrefix(deriveSplitOutputPrefix(value));
    markChanged();
  };

  useEffect(() => {
    if (sharedSource?.sourcePath && sharedSource.origin !== "split") {
      applyPathSource(sharedSource.sourcePath);
    }
  }, [sharedSource?.updatedAtMs]);

  const pickFile = async () => {
    const selected = await selectJsonFile();
    if (!selected) return;
    applyPathSource(selected);
    onSharedSourceChange(createSharedSource({
      sourcePath: selected,
      origin: "split",
      sourceKind: "file",
      detectedKind: "sub2api",
    }));
  };

  const updateInputPath = (value: string) => {
    applyPathSource(value);
    if (value.trim()) {
      onSharedSourceChange(createSharedSource({
        sourcePath: value,
        origin: "split",
        sourceKind: "file",
        detectedKind: detectJsonKindFromPath(value),
      }));
    }
  };

  const updateJsonContent = (value: string) => {
    setJsonContent(value);
    markChanged();
  };

  const updatePrefix = (value: string) => {
    prefixEditedRef.current = true;
    setPrefix(value);
    markChanged();
  };

  const updateChunkSize = (value: number) => {
    setChunkSize(value);
    markChanged();
  };

  const changeSourceMode = (value: SplitSourceMode) => {
    setSourceMode(value);
    markChanged();
  };

  return {
    draft,
    revision,
    sourceMode,
    inputPath,
    jsonContent,
    prefix,
    chunkSize,
    sourceReady,
    detectedKind,
    validationIssue,
    canExecute,
    sourceNotice,
    actions: {
      pickFile,
      updateInputPath,
      updateJsonContent,
      updatePrefix,
      updateChunkSize,
      changeSourceMode,
    },
  };
}

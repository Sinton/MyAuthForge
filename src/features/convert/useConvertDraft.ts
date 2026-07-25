import { useEffect, useMemo, useState } from "react";
import { selectDirectory, selectJsonFile, selectJsonFiles, selectSaveJson } from "../../api/dialog";
import {
  createSharedSource,
  detectJsonKindFromContent,
  detectJsonKindFromPath,
  recommendedConvertMode,
} from "../../lib/workflow";
import type {
  ConvertOutputPreferences,
  ConvertRequest,
  ForwardOutputMode,
  ReverseOutputMode,
  ReverseRequest,
  SharedSourceSetter,
  SharedSourceState,
} from "../../types";
import type { ConvertMode, ConvertSourceItem, ConvertSourceMode } from "./ConvertSourcePicker";
import {
  convertOutput,
  convertSource,
  convertSourceItem,
  dedupeSources,
  isJsonPath,
  loadOutputPreferences,
  reverseOutput,
  saveOutputPreferences,
  singleJsonSource,
  validateFileSources,
  validateOutputPreferences,
  validateReverseBatchSize,
} from "./convertModel";

type UseConvertDraftOptions = {
  sharedSource?: SharedSourceState | null;
  onSharedSourceChange: SharedSourceSetter;
};

export function useConvertDraft({ sharedSource, onSharedSourceChange }: UseConvertDraftOptions) {
  const [mode, setMode] = useState<ConvertMode>("toSub2api");
  const [sourceMode, setSourceMode] = useState<ConvertSourceMode>("path");
  const [inputSources, setInputSources] = useState<ConvertSourceItem[]>([]);
  const [outputPreferences, setOutputPreferences] = useState<ConvertOutputPreferences>(loadOutputPreferences);
  const [jsonContent, setJsonContent] = useState("");
  const [recursive, setRecursive] = useState(true);
  const [sourceIssue, setSourceIssue] = useState("");
  const [revision, setRevision] = useState(0);

  const { forwardMode, reverseMode, outputPath, outputDir, chunkSize, reverseBatchSize } = outputPreferences;
  const primarySourcePath = inputSources[0]?.path ?? "";
  const fileSourceIssue = useMemo(() => validateFileSources(mode, inputSources), [inputSources, mode]);
  const activeSourceIssue = sourceMode === "path" ? sourceIssue || fileSourceIssue : "";
  const sourceReady = sourceMode === "path" ? inputSources.length > 0 && !activeSourceIssue : jsonContent.trim().length > 0;
  const detectedKind = useMemo(
    () =>
      sourceMode === "inline"
        ? detectJsonKindFromContent(jsonContent)
        : primarySourcePath
          ? detectJsonKindFromPath(primarySourcePath)
          : "unknown",
    [jsonContent, primarySourcePath, sourceMode],
  );
  const recommendedMode = recommendedConvertMode(detectedKind);
  const reverseBatchIssue = mode === "toCpa" && reverseMode === "batched_directories"
    ? validateReverseBatchSize(reverseBatchSize)
    : "";
  const outputIssue = validateOutputPreferences(mode, outputPreferences);

  useEffect(() => {
    saveOutputPreferences(outputPreferences);
  }, [outputPreferences]);

  useEffect(() => {
    if (!sharedSource?.sourcePath) return;
    setInputSources([convertSourceItem(sharedSource.sourcePath, sharedSource.sourceKind)]);
    setSourceMode("path");
    setSourceIssue("");
    if (sharedSource.detectedKind === "sub2api") setMode("toCpa");
    if (sharedSource.detectedKind === "cpa-token") setMode("toSub2api");
    setRevision((value) => value + 1);
  }, [sharedSource?.updatedAtMs]);

  const touch = () => setRevision((value) => value + 1);

  const updateOutputPreferences = (patch: Partial<ConvertOutputPreferences>) => {
    setOutputPreferences((current) => ({ ...current, ...patch }));
    touch();
  };

  const switchConvertMode = (nextMode: ConvertMode) => {
    if (nextMode === mode) return;
    setMode(nextMode);
    setSourceMode("path");
    setInputSources([]);
    setJsonContent("");
    setSourceIssue("");
    onSharedSourceChange(null);
    touch();
  };

  const updateSources = (items: ConvertSourceItem[], replace = false) => {
    const next = dedupeSources(replace ? items : [...inputSources, ...items]);
    setInputSources(next);
    setSourceIssue("");
    const first = next[0];
    onSharedSourceChange(first ? createSharedSource({ sourcePath: first.path, origin: "convert", sourceKind: first.kind }) : null);
    touch();
  };

  const pickInputDirectory = async () => {
    const selected = await selectDirectory();
    if (selected) updateSources([{ path: selected, kind: "directory" }]);
  };

  const pickInputFiles = async () => {
    if (mode === "toSub2api") {
      const selected = await selectJsonFiles();
      if (selected.length > 0) updateSources(selected.map((path) => ({ path, kind: "file" })));
      return;
    }
    const selected = await selectJsonFile();
    if (selected) updateSources([{ path: selected, kind: "file" }], true);
  };

  const handleDroppedPaths = (paths: string[]) => {
    const cleanPaths = paths.map((path) => path.trim()).filter(Boolean);
    if (mode === "toCpa") {
      if (cleanPaths.length !== 1) {
        setSourceIssue("Sub2API → CPA/Token 每次只能处理一个 JSON 文件，请重新拖入。");
        touch();
        return;
      }
      if (!isJsonPath(cleanPaths[0])) {
        setSourceIssue("反向转换只接受单个 .json 文件，不支持目录或其他文件类型。");
        touch();
        return;
      }
      updateSources([{ path: cleanPaths[0], kind: "file" }], true);
      return;
    }
    updateSources(cleanPaths.map((path) => convertSourceItem(path)));
  };

  const removeInputSource = (path: string) => {
    const next = inputSources.filter((source) => source.path !== path);
    setInputSources(next);
    setSourceIssue("");
    const first = next[0];
    onSharedSourceChange(first ? createSharedSource({ sourcePath: first.path, origin: "convert", sourceKind: first.kind }) : null);
    touch();
  };

  const clearInputSources = () => {
    setInputSources([]);
    setSourceIssue("");
    onSharedSourceChange(null);
    touch();
  };

  const changeSourceMode = (nextMode: ConvertSourceMode) => {
    setSourceMode(nextMode);
    setSourceIssue("");
    const first = inputSources[0];
    onSharedSourceChange(nextMode === "path" && first ? createSharedSource({ sourcePath: first.path, origin: "convert", sourceKind: first.kind }) : null);
    touch();
  };

  const updateJsonContent = (value: string) => {
    setJsonContent(value);
    touch();
  };

  const updateRecursive = (value: boolean) => {
    setRecursive(value);
    touch();
  };

  const pickOutput = async () => {
    if (mode === "toSub2api") {
      if (forwardMode === "text") return;
      const selected = await selectSaveJson(outputPath || "sub2api-output.json");
      if (selected) updateOutputPreferences({ outputPath: selected });
      return;
    }
    if (reverseMode === "text") return;
    const selected = await selectDirectory();
    if (selected) updateOutputPreferences({ outputDir: selected });
  };

  const buildConvertRequest = (
    outputMode: ForwardOutputMode,
    overwriteExisting = false,
    taskId?: string,
    preparedTaskId?: string | null,
  ): ConvertRequest => ({
    task_id: taskId ?? null,
    prepared_task_id: preparedTaskId ?? null,
    source: convertSource(sourceMode, inputSources, jsonContent, recursive),
    output: convertOutput(outputMode, outputPath, chunkSize),
    overwrite_existing: overwriteExisting,
  });

  const buildReverseRequest = (
    outputMode: ReverseOutputMode,
    overwriteExisting = false,
    taskId?: string,
    preparedTaskId?: string | null,
  ): ReverseRequest => ({
    source: singleJsonSource(sourceMode, primarySourcePath, jsonContent),
    output: reverseOutput(outputMode, outputDir, reverseBatchSize),
    task_id: taskId ?? null,
    prepared_task_id: preparedTaskId ?? null,
    overwrite_existing: overwriteExisting,
  });

  return {
    mode,
    sourceMode,
    inputSources,
    outputPreferences,
    jsonContent,
    recursive,
    primarySourcePath,
    activeSourceIssue,
    sourceReady,
    detectedKind,
    recommendedMode,
    reverseBatchIssue,
    outputIssue,
    revision,
    buildConvertRequest,
    buildReverseRequest,
    actions: {
      switchConvertMode,
      changeSourceMode,
      pickInputFiles,
      pickInputDirectory,
      handleDroppedPaths,
      removeInputSource,
      clearInputSources,
      updateJsonContent,
      updateRecursive,
      updateOutputPreferences,
      pickOutput,
    },
  };
}

export type ConvertDraftController = ReturnType<typeof useConvertDraft>;

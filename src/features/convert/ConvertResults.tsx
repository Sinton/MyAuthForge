import { ArrowLeftRight, Clipboard, Scissors } from "lucide-react";
import { TaskResultCard, WorkflowActionBar } from "../../components/ui";
import { createSharedSource } from "../../lib/workflow";
import { copyToClipboard } from "../../platform/client";
import type { ConvertSummary, ReverseSummary, SharedSourceSetter, TaskFileItem, WorkflowNavigate } from "../../types";
import { MemoryJsonOutput } from "./MemoryJsonOutput";

export function ConvertResult({
  summary,
  onSharedSourceChange,
  onNavigate,
}: {
  summary: ConvertSummary;
  onSharedSourceChange: SharedSourceSetter;
  onNavigate: WorkflowNavigate;
}) {
  const splitPath = summary.output_path ?? "";
  const diskFiles = convertFiles(summary);
  const memoryFiles = summary.json_text ? [{ name: "sub2api-output.json", content: summary.json_text }] : summary.part_texts;
  const copyOutput = summary.output_path ?? summary.part_files[0] ?? summary.json_text ?? "";
  const outputSource = splitPath
    ? createSharedSource({ sourcePath: splitPath, origin: "convert", sourceKind: "file", detectedKind: "sub2api" })
    : null;

  return (
    <TaskResultCard
      title="Sub2API 转换结果"
      description="已按账号维度汇总转换结果，必要时可展开原始数据排查。"
      conclusion={{
        tone: summary.skipped_invalid || summary.issues.length ? "warning" : "success",
        title: diskFiles.length ? `已生成 ${diskFiles.length} 个输出文件` : "已生成页面 JSON",
        description: summary.skipped_invalid || summary.issues.length ? "部分账号未能转换，请查看问题列表。" : "转换完成，可继续分片或复制输出路径。",
      }}
      metrics={[
        { label: "输入文件", value: summary.input_files, tone: "blue" },
        { label: "粘贴 JSON", value: summary.input_contents, tone: "muted" },
        { label: "输出账号", value: summary.accounts, tone: "green" },
        { label: "重复跳过", value: summary.duplicates_skipped, tone: summary.duplicates_skipped ? "amber" : "muted" },
        { label: "无效跳过", value: summary.skipped_invalid, tone: summary.skipped_invalid ? "red" : "muted" },
      ]}
      files={diskFiles}
      issues={summary.issues.map((message) => ({ message, tone: "warning" }))}
      raw={convertDebugSummary(summary)}
    >
      <MemoryJsonOutput files={memoryFiles} title="Sub2API 页面 JSON" />
      <WorkflowActionBar
        title="下一步动作"
        description="转换完成后可以继续处理输出，或回到来源预检。"
        actions={[
          {
            key: "copy-output",
            label: diskFiles.length ? "复制输出路径" : "复制页面 JSON",
            description: diskFiles.length ? "复制第一个输出文件路径" : "复制未写入磁盘的 Sub2API JSON",
            icon: <Clipboard size={15} />,
            disabled: !copyOutput,
            onSelect: async () => {
              await copyToClipboard(copyOutput);
            },
          },
          {
            key: "split",
            label: "继续分片",
            description: splitPath ? "带入 Sub2API 输出文件" : "需要先写入输出文件",
            icon: <Scissors size={15} />,
            tone: "primary",
            disabled: !outputSource,
            onSelect: () => {
              if (!outputSource) return;
              onSharedSourceChange(outputSource);
              onNavigate("split", outputSource);
            },
          },
        ]}
      />
    </TaskResultCard>
  );
}

export function ReverseResult({
  summary,
  onSharedSourceChange,
  onNavigate,
}: {
  summary: ReverseSummary;
  onSharedSourceChange: SharedSourceSetter;
  onNavigate: WorkflowNavigate;
}) {
  const diskFiles = reverseFiles(summary);
  const outputSource = summary.output_dir
    ? createSharedSource({ sourcePath: summary.output_dir, origin: "convert", sourceKind: "directory", detectedKind: "cpa-token" })
    : null;

  return (
    <TaskResultCard
      title="CPA/Token 反导出结果"
      description="CPA 始终保持一个账号一份 JSON；页面模式可逐个查看，文件模式可按目录分组。"
      conclusion={{
        tone: summary.skipped ? "warning" : "success",
        title: summary.output_dir
          ? `已写入 ${summary.written} 个认证文件${summary.batches ? `，共 ${summary.batches} 个批次` : ""}`
          : `已生成 ${summary.files.length} 个内存文件`,
        description: summary.skipped ? "部分账号缺少 email 已跳过，请检查来源数据。" : "反导出完成，可继续用于预检或互转。",
      }}
      metrics={[
        { label: "读取账号", value: summary.accounts, tone: "blue" },
        { label: "写入文件", value: summary.written, tone: "green" },
        { label: "批次目录", value: summary.batches, tone: summary.batches ? "green" : "muted" },
        { label: "每批账号", value: summary.batch_size ?? "未分组", tone: "muted" },
        { label: "跳过账号", value: summary.skipped, tone: summary.skipped ? "amber" : "muted" },
        { label: "内存文件", value: summary.files.length, tone: summary.files.length ? "blue" : "muted" },
      ]}
      files={diskFiles}
      issues={summary.skipped ? [{ message: `${summary.skipped} 个账号缺少 email，已跳过。`, tone: "warning" }] : []}
      raw={reverseDebugSummary(summary)}
    >
      <MemoryJsonOutput files={summary.output_dir ? [] : summary.files} title="CPA/Token 页面 JSON" />
      <WorkflowActionBar
        title="下一步动作"
        description="反导出后可以复制输出目录，或把目录继续用于互转/预检。"
        actions={[
          {
            key: "copy-output",
            label: summary.output_dir ? "复制输出目录" : "复制内存文件",
            description: summary.output_dir ? "复制 CPA/Token 输出目录" : "复制第一个内存 JSON",
            icon: <Clipboard size={15} />,
            disabled: !summary.output_dir && summary.files.length === 0,
            onSelect: async () => {
              await copyToClipboard(summary.output_dir ?? summary.files[0]?.content ?? "");
            },
          },
          {
            key: "to-convert",
            label: "继续互转",
            description: outputSource ? "带入导出目录" : "需要先写入目录",
            icon: <ArrowLeftRight size={15} />,
            tone: "primary",
            disabled: !outputSource,
            onSelect: () => {
              if (!outputSource) return;
              onSharedSourceChange(outputSource);
              onNavigate("convert", outputSource);
            },
          },
        ]}
      />
    </TaskResultCard>
  );
}

function convertFiles(summary: ConvertSummary): TaskFileItem[] {
  const files: TaskFileItem[] = [];
  if (summary.output_path) files.push({ path: summary.output_path });
  files.push(...summary.part_files.map((path) => ({ path })));
  return files;
}

function reverseFiles(summary: ReverseSummary): TaskFileItem[] {
  return summary.output_dir && summary.written > 0 ? [{ name: "输出目录", path: summary.output_dir }] : [];
}

function convertDebugSummary(summary: ConvertSummary) {
  return {
    ...summary,
    json_text: summary.json_text ? `[页面 JSON，${summary.json_text.length} 个字符]` : null,
    part_texts: summary.part_texts.map((file) => ({ name: file.name, content: `[${file.content.length} 个字符]` })),
  };
}

function reverseDebugSummary(summary: ReverseSummary) {
  return {
    ...summary,
    files: summary.files.map((file) => ({ name: file.name, content: `[${file.content.length} 个字符]` })),
  };
}

import { ArrowLeftRight, Clipboard, Play } from "lucide-react";
import { TaskResultCard, WorkflowActionBar } from "../../components/ui";
import { copyToClipboard } from "../../platform/client";
import type { SplitSummary, Sub2apiPreviewSummary, TaskFileItem, WorkflowNavigate } from "../../types";
import { previewIssues } from "./splitModel";

export function SplitPreviewCard({
  preview,
  validationIssue,
  canExecute,
  busy,
  onExecute,
}: {
  preview: Sub2apiPreviewSummary;
  validationIssue: string;
  canExecute: boolean;
  busy: boolean;
  onExecute: () => void;
}) {
  return (
    <TaskResultCard
      title="分片预览"
      description={preview.source === "inline" ? "来源：粘贴 JSON" : "来源：文件"}
      metrics={[
        { label: "账号总数", value: preview.accounts, tone: "blue" },
        { label: "每片账号", value: preview.chunk_size, tone: "muted" },
        { label: "预计分片", value: preview.estimated_parts, tone: preview.estimated_parts ? "green" : "amber" },
      ]}
      issues={previewIssues(preview, validationIssue)}
      raw={preview}
    >
      <WorkflowActionBar
        title="确认执行"
        description="预览无误后直接开始写入分片文件。"
        actions={[
          {
            key: "execute",
            label: "确认分片",
            description: canExecute ? "按当前预览执行" : "请先修正错误",
            icon: <Play size={15} />,
            tone: "primary",
            disabled: busy || !canExecute || preview.issues.some((issue) => issue.includes("失败") || issue.includes("缺少")),
            onSelect: onExecute,
          },
        ]}
      />
    </TaskResultCard>
  );
}

export function SplitResult({ summary, onNavigate }: { summary: SplitSummary; onNavigate: WorkflowNavigate }) {
  return (
    <TaskResultCard
      title="Sub2API 分片结果"
      description="已按指定数量拆分账号，文件清单可直接复制路径。"
      conclusion={{
        tone: summary.part_files.length || summary.part_texts.length ? "success" : "warning",
        title: `已生成 ${summary.part_files.length + summary.part_texts.length} 个分片`,
        description: summary.part_files.length ? "分片文件已写入磁盘，可复制路径继续使用。" : "未写入磁盘，仅生成可复制的内存分片。",
      }}
      metrics={[
        { label: "账号总数", value: summary.accounts, tone: "blue" },
        { label: "每片账号", value: summary.chunk_size, tone: "muted" },
        { label: "生成分片", value: summary.part_files.length + summary.part_texts.length, tone: "green" },
      ]}
      files={splitFiles(summary)}
      raw={summary}
    >
      <WorkflowActionBar
        title="下一步动作"
        description="分片完成后可以复制路径，或回到互转继续处理。"
        actions={[
          {
            key: "copy-all",
            label: "复制全部路径",
            description: `${summary.part_files.length} 个磁盘文件`,
            icon: <Clipboard size={15} />,
            disabled: summary.part_files.length === 0,
            onSelect: async () => {
              await copyToClipboard(summary.part_files.join("\n"));
            },
          },
          {
            key: "convert",
            label: "返回互转",
            description: "继续处理账号 JSON",
            icon: <ArrowLeftRight size={15} />,
            onSelect: () => onNavigate("convert"),
          },
        ]}
      />
    </TaskResultCard>
  );
}

function splitFiles(summary: SplitSummary): TaskFileItem[] {
  return [
    ...summary.part_files.map((path) => ({ path })),
    ...summary.part_texts.map((file) => ({ name: file.name, content: file.content })),
  ];
}

import { ArrowLeftRight, FolderSearch, Radar, Scissors } from "lucide-react";
import type { ReactNode } from "react";
import type { TabId } from "../types";

export type AppTabDefinition = {
  id: TabId;
  label: string;
  shortLabel: string;
  description: string;
  icon: ReactNode;
};

export const APP_TABS: AppTabDefinition[] = [
  { id: "inspect", label: "Codex 账号巡检", shortLabel: "巡检", description: "本地认证文件健康度与额度探测", icon: <Radar /> },
  { id: "convert", label: "账号 JSON 互转", shortLabel: "互转", description: "CPA / Token 与 Sub2API 格式互转", icon: <ArrowLeftRight /> },
  { id: "scan", label: "目录预检", shortLabel: "预检", description: "统计目录 JSON 数量与来源类型", icon: <FolderSearch /> },
  { id: "split", label: "Sub2API 分片", shortLabel: "分片", description: "把超大 Sub2API 文件拆成小片", icon: <Scissors /> },
];

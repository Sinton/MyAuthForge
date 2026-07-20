import { ExternalLink, FileJson, FolderOpen, RefreshCw } from "lucide-react";
import { DropdownButton } from "../../components/ui";
import type { InspectController } from "./useInspectController";

type AuthSourceDropdownProps = {
  controller: InspectController;
  disabled?: boolean;
};

export function AuthSourceDropdown({ controller, disabled = false }: AuthSourceDropdownProps) {
  const { state } = controller;
  return (
    <DropdownButton
      label="选择认证来源"
      icon={state.loadingDirectory ? <RefreshCw size={16} className="spin" /> : <ExternalLink size={16} />}
      disabled={disabled}
      items={[
        {
          key: "directory",
          label: "选择文件夹",
          description: "扫描目录内的认证 JSON",
          icon: <FolderOpen />,
          onSelect: controller.pickAuthSourceDirectory,
        },
        {
          key: "json-file",
          label: "选择 JSON 文件",
          description: "只加载指定认证文件",
          icon: <FileJson />,
          onSelect: controller.pickJsonFile,
        },
      ]}
    />
  );
}

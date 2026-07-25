import { getCurrentWebview } from "@tauri-apps/api/webview";

export function listenWebviewDragDrop(handler: Parameters<ReturnType<typeof getCurrentWebview>["onDragDropEvent"]>[0]) {
  return getCurrentWebview().onDragDropEvent(handler);
}

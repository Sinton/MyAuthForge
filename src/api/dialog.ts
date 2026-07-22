import { open, save } from "@tauri-apps/plugin-dialog";

export async function selectDirectory() {
  const selected = await open({ directory: true, multiple: false });
  return typeof selected === "string" ? selected : null;
}

export async function selectJsonFile() {
  const selected = await open({ multiple: false, filters: [{ name: "JSON", extensions: ["json"] }] });
  return typeof selected === "string" ? selected : null;
}

export async function selectJsonFiles() {
  const selected = await open({ multiple: true, filters: [{ name: "JSON", extensions: ["json"] }] });
  if (Array.isArray(selected)) return selected;
  return typeof selected === "string" ? [selected] : [];
}

export async function selectSaveJson(defaultPath: string) {
  return save({ defaultPath, filters: [{ name: "JSON", extensions: ["json"] }] });
}

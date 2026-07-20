export function fileName(path: string) {
  return path.split(/[\\/]/).pop() ?? path;
}

export function parentDir(path: string) {
  const trimmed = path.trim().replace(/[\\/]+$/, "");
  const index = Math.max(trimmed.lastIndexOf("\\"), trimmed.lastIndexOf("/"));
  return index >= 0 ? trimmed.slice(0, index) : "";
}

export function trashDirForInput(path: string) {
  const trimmed = path.trim().replace(/[\\/]+$/, "");
  if (!trimmed) return "废纸箱";
  if (trimmed.toLowerCase().endsWith(".json")) {
    const parent = parentDir(trimmed);
    return parent ? `${parent}\\废纸箱` : "废纸箱";
  }
  return `${trimmed}\\废纸箱`;
}

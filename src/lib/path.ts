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
    return parent ? joinDisplayPath(parent, "废纸箱") : "废纸箱";
  }
  return joinDisplayPath(trimmed, "废纸箱");
}

export function pathIdentityKey(path: string) {
  const trimmed = path.trim().replace(/[\\/]+$/, "");
  if (!trimmed) return "";
  if (looksLikeWindowsPath(trimmed)) return trimmed.replace(/\//g, "\\").toLowerCase();
  return trimmed;
}

export function preferredPathSeparator(path: string): "\\" | "/" {
  return looksLikeWindowsPath(path) || path.lastIndexOf("\\") > path.lastIndexOf("/") ? "\\" : "/";
}

function joinDisplayPath(parent: string, child: string) {
  return `${parent}${preferredPathSeparator(parent)}${child}`;
}

function looksLikeWindowsPath(path: string) {
  return /^[a-z]:[\\/]/i.test(path) || path.startsWith("\\\\") || path.includes("\\");
}

export const clientStorage = {
  get(key: string) {
    try {
      return typeof window === "undefined" ? null : window.localStorage.getItem(key);
    } catch {
      return null;
    }
  },
  set(key: string, value: string) {
    try {
      if (typeof window !== "undefined") window.localStorage.setItem(key, value);
    } catch {
      // Storage is optional; in-memory state remains authoritative.
    }
  },
  remove(key: string) {
    try {
      if (typeof window !== "undefined") window.localStorage.removeItem(key);
    } catch {
      // Storage is optional; in-memory state remains authoritative.
    }
  },
};

export async function copyToClipboard(value: string) {
  if (!value || typeof navigator === "undefined" || !navigator.clipboard) return false;
  await navigator.clipboard.writeText(value);
  return true;
}

export function reloadClient() {
  if (typeof window !== "undefined") window.location.reload();
}

export function openExternal(url: string) {
  if (typeof window === "undefined" || !isTrustedExternalUrl(url)) return false;
  window.open(url, "_blank", "noopener,noreferrer");
  return true;
}

export function isTrustedExternalUrl(url: string) {
  try {
    const parsed = new URL(url);
    return parsed.protocol === "https:" && parsed.hostname === "github.com";
  } catch {
    return false;
  }
}

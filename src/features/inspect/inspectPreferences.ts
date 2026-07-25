import { clientStorage } from "../../platform/client";

const INSPECT_PROXY_STORAGE_KEY = "sub2api.inspect.proxy";

export function readStoredInspectProxy() {
  return clientStorage.get(INSPECT_PROXY_STORAGE_KEY) ?? "";
}

export function persistInspectProxy(value: string) {
  const proxy = value.trim();
  if (proxy) clientStorage.set(INSPECT_PROXY_STORAGE_KEY, proxy);
  else clientStorage.remove(INSPECT_PROXY_STORAGE_KEY);
}

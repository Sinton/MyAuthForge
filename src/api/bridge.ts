import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { normalizeCommandError } from "./errors";

export async function invokeCommand<T>(command: string, payload: Record<string, unknown>) {
  try {
    return await invoke<T>(command, payload);
  } catch (error) {
    throw normalizeCommandError(error);
  }
}

export function listenPayload<T>(eventName: string, handler: (payload: T) => void) {
  return listen<T>(eventName, (event) => handler(event.payload));
}

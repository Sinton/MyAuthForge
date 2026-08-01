import type { ProtocolManifest } from "../types";
import { invokeCommand } from "./bridge";
import { TAURI_COMMAND } from "./protocol";

export function getProtocolManifest() {
  return invokeCommand<ProtocolManifest>(TAURI_COMMAND.getProtocolManifest, {});
}

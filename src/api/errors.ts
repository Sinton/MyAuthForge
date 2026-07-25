import type { CommandErrorCategory, CommandErrorPayload } from "../types";

export class TauriCommandError extends Error {
  readonly code: string;
  readonly category: CommandErrorCategory;
  readonly retryable: boolean;

  constructor(payload: CommandErrorPayload) {
    super(payload.message);
    this.name = "TauriCommandError";
    this.code = payload.code;
    this.category = payload.category;
    this.retryable = payload.retryable;
  }
}

export function normalizeCommandError(error: unknown): Error {
  if (error instanceof Error) return error;
  const payload = commandErrorPayload(error);
  if (payload) return new TauriCommandError(payload);
  return new Error(typeof error === "string" ? error : "桌面命令执行失败");
}

export function isTaskCancelledError(error: unknown): boolean {
  return error instanceof TauriCommandError && (error.category === "cancelled" || error.code === "task_cancelled");
}

function commandErrorPayload(error: unknown): CommandErrorPayload | null {
  if (typeof error === "string") {
    try {
      return commandErrorPayload(JSON.parse(error) as unknown);
    } catch {
      return null;
    }
  }
  if (!error || typeof error !== "object") return null;
  const value = error as Record<string, unknown>;
  if (typeof value.message !== "string" || typeof value.code !== "string") return null;
  return {
    code: value.code,
    category: isCommandErrorCategory(value.category) ? value.category : "internal",
    message: value.message,
    retryable: value.retryable === true,
  };
}

function isCommandErrorCategory(value: unknown): value is CommandErrorCategory {
  return ["validation", "not_found", "conflict", "network", "io", "task", "cancelled", "internal"].includes(String(value));
}

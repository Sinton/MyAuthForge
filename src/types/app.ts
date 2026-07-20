import type { TabId } from "./navigation";

export type LogLevel = "info" | "success" | "warning" | "error";
export type LogScope = TabId | "app";

export type AppLogEntry = {
  id: string;
  level: LogLevel;
  scope: LogScope;
  message: string;
  detail?: unknown;
  createdAtMs: number;
};

export type AppendLog = (message: string, level?: LogLevel, detail?: unknown, scope?: LogScope) => void;

export type RunTask = <T>(name: string, task: () => Promise<T>, scope?: LogScope) => Promise<T | undefined>;

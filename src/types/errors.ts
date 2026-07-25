export type CommandErrorCategory = "validation" | "not_found" | "conflict" | "network" | "io" | "task" | "cancelled" | "internal";

export type CommandErrorPayload = {
  code: string;
  category: CommandErrorCategory;
  message: string;
  retryable: boolean;
};

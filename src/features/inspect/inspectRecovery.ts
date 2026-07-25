import type { InspectSummary, TaskSnapshot } from "../../types";

export function inspectSummaryFromTask(task: TaskSnapshot): InspectSummary {
  const outcomeSummary = task.outcome?.summary;
  return {
    total: nonNegativeInteger(outcomeSummary?.total) ?? nonNegativeInteger(task.total) ?? 0,
    counts: numericCounts(outcomeSummary?.counts, task.counts),
    results: [],
  };
}

export function formatTaskTime(value: string) {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleTimeString();
}

function numericCounts(value: unknown, fallback: Record<string, number>) {
  if (!value || typeof value !== "object" || Array.isArray(value)) return { ...fallback };
  return Object.fromEntries(
    Object.entries(value)
      .map(([key, count]) => [key, nonNegativeInteger(count)] as const)
      .filter((entry): entry is readonly [string, number] => entry[1] !== null),
  );
}

function nonNegativeInteger(value: unknown) {
  return typeof value === "number" && Number.isFinite(value) && value >= 0 ? Math.floor(value) : null;
}

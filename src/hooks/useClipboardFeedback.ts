import { useCallback } from "react";
import { copyToClipboard } from "../platform/client";
import { useTransientFlag } from "./useTransientFlag";

export function useClipboardFeedback(durationMs = 1200) {
  const { active: copied, trigger, clear } = useTransientFlag(durationMs);

  const copy = useCallback(
    async (value: string) => {
      if (!value) {
        clear();
        return false;
      }
      try {
        const success = await copyToClipboard(value);
        if (success) trigger();
        else clear();
        return success;
      } catch {
        clear();
        return false;
      }
    },
    [clear, trigger],
  );

  return { copied, copy };
}

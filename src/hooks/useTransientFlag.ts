import { useCallback, useEffect, useRef, useState } from "react";

export function useTransientFlag(defaultDurationMs = 1200) {
  const [active, setActive] = useState(false);
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const clear = useCallback(() => {
    if (timerRef.current) clearTimeout(timerRef.current);
    timerRef.current = null;
    setActive(false);
  }, []);

  const trigger = useCallback(
    (durationMs = defaultDurationMs) => {
      if (timerRef.current) clearTimeout(timerRef.current);
      setActive(true);
      timerRef.current = setTimeout(() => {
        timerRef.current = null;
        setActive(false);
      }, durationMs);
    },
    [defaultDurationMs],
  );

  useEffect(() => () => {
    if (timerRef.current) clearTimeout(timerRef.current);
  }, []);

  return { active, trigger, clear };
}

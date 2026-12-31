import { useCallback, useRef, useState } from 'react';
import type { Core, Limit } from '../core/core';

/** What each place takes. The list is asked for once, when somebody wants to send or edit. */
export function useLimits(core: Core) {
  const [limits, setLimits] = useState<readonly Limit[]>([]);
  const asked = useRef(false);
  const load = useCallback(() => {
    if (asked.current) return;
    asked.current = true;
    void core.limits().then(setLimits);
  }, [core]);

  /** Gives back why it did not work, or nothing. */
  const keep = useCallback(async (list: Promise<Limit[]>) => {
    try {
      setLimits(await list);
      return '';
    } catch (why) {
      return String(why);
    }
  }, []);
  return {
    ...{ limits, load },
    save: useCallback((all: Limit[]) => keep(core.saveLimits(all)), [core, keep]),
    reset: useCallback(() => keep(core.resetLimits()), [core, keep]),
  };
}

export type LimitList = ReturnType<typeof useLimits>;

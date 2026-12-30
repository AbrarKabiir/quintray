import { useCallback, useState } from 'react';
import type { Core, FoundFile } from '../core/core';

/** Only a slow drive takes long enough for a word about it. */
const SLOW = 150;

export type Look = (paths: string[]) => Promise<FoundFile[]>;

/** Looks at the files that came in. `looking` counts them when it takes a while, and is 0 otherwise. */
export function useLook(core: Core): { looking: number; look: Look } {
  const [looking, setLooking] = useState(0);
  const look = useCallback(
    async (paths: string[]) => {
      if (paths.length === 0) return [];
      const slow = setTimeout(() => setLooking(paths.length), SLOW);
      try {
        return await core.look(paths);
      } finally {
        clearTimeout(slow);
        setLooking(0);
      }
    },
    [core],
  );
  return { looking, look };
}

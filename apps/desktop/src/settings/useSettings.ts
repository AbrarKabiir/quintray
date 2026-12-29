import { useCallback, useRef, useState } from 'react';
import type { Core, Settings } from '../core/core';

/** The person's choices. Each change counts at once and is saved behind it. */
export function useSettings(core: Core, saved: Settings) {
  const [settings, setSettings] = useState(saved);
  const [unsaved, setUnsaved] = useState(false);
  const now = useRef(saved);

  const change = useCallback(
    (part: Partial<Settings>) => {
      now.current = { ...now.current, ...part };
      setSettings(now.current);
      core.save(now.current).then(
        () => setUnsaved(false),
        () => setUnsaved(true),
      );
    },
    [core],
  );
  return { settings, unsaved, change };
}

export type Choices = ReturnType<typeof useSettings>;

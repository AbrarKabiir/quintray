import { useCallback, useEffect, useState } from 'react';
import type { Core, Engines } from '../core/core';

/** Which engines are there. `null` until they have been looked for. */
export function useEngines(core: Core) {
  const [engines, setEngines] = useState<Engines | null>(null);
  const look = useCallback(async () => {
    const found = await core.engines();
    setEngines(found);
    return found;
  }, [core]);
  useEffect(() => void look(), [look]);
  return { engines, look };
}

export const missing = (engines: Engines) =>
  engines.list.filter(({ version }) => version === null).map(({ id }) => id);

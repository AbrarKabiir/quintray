import { useCallback, useEffect, useRef, useState } from 'react';
import type { Core } from '../core/core';
import { passed, type Works, works } from '../jobs';

/** The question that is open while the window waits for an answer, or `null`. */
export function useClosing(core: Core, files: readonly Works[], others: readonly Works[]) {
  const [open, setOpen] = useState(false);
  const all = [...files, ...others];
  const jobs = all.filter(works).length;
  const onlyFiles = !others.some(works);
  const busy = useRef(false);
  useEffect(() => {
    busy.current = jobs > 0;
  }, [jobs]);

  useEffect(() => core.onClosing(() => (busy.current ? setOpen(true) : core.close())), [core]);

  const keep = useCallback(() => {
    setOpen(false);
    core.stayOpen();
  }, [core]);

  // The work can end while the question is there. Then there is nothing left to stop.
  useEffect(() => {
    if (open && jobs === 0) keep();
  }, [open, jobs, keep]);

  if (!open || jobs === 0) return null;
  return { jobs, onlyFiles, ready: all.some(passed), keep, stop: core.close };
}

export type Asked = NonNullable<ReturnType<typeof useClosing>>;

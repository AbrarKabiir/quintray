import { useCallback, useEffect, useRef, useState } from 'react';
import { passed, type Row, works } from '../convert/files';
import type { Core } from '../core/core';

/** The question that is open while the window waits for an answer, or `null`. */
export function useClosing(core: Core, rows: readonly Row[]) {
  const [open, setOpen] = useState(false);
  const files = rows.filter(works).length;
  const busy = useRef(false);
  useEffect(() => {
    busy.current = files > 0;
  }, [files]);

  useEffect(() => core.onClosing(() => (busy.current ? setOpen(true) : core.close())), [core]);

  const keep = useCallback(() => {
    setOpen(false);
    core.stayOpen();
  }, [core]);

  // The work can end while the question is there. Then there is nothing left to stop.
  useEffect(() => {
    if (open && files === 0) keep();
  }, [open, files, keep]);

  if (!open || files === 0) return null;
  return { files, ready: rows.some(passed), keep, stop: core.close };
}

export type Asked = NonNullable<ReturnType<typeof useClosing>>;

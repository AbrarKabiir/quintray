import { useEffect, useRef, useState } from 'react';
import type { Core, FoundFile } from '../core/core';
import { roomFor } from './route';
import type { Look } from './useLook';

const NOTHING_COPIED = 'Nothing to paste. Copy a file or a picture first.';

const FIELDS = 'input:not([type="radio"], [type="checkbox"], [type="range"])';

interface Room {
  /** Files that belong here. The room opens. */
  take: (found: FoundFile[]) => void;
  tell: (words: string) => void;
}

/** Files can be dropped or pasted in every room, and find their own. True while some are held over. */
export function useBring(
  core: Core,
  look: Look,
  inOffice: boolean,
  rooms: Record<'convert' | 'documents', Room>,
): boolean {
  const [over, setOver] = useState(false);
  // The listeners stay the same, and always see the newest of these.
  const now = useRef({ inOffice, rooms });
  useEffect(() => {
    now.current = { inOffice, rooms };
  });

  useEffect(() => {
    const bring = async (paths: string[]) => {
      const { inOffice } = now.current;
      const found = await look(paths);
      if (found.length > 0) now.current.rooms[roomFor(found, inOffice)].take(found);
    };
    const paste = (event: ClipboardEvent) => {
      // Words that are pasted into a field stay there.
      if (event.target instanceof Element && event.target.matches(FIELDS)) return;
      void core.paste().then((paths) => {
        if (paths.length > 0) return bring(paths);
        const { inOffice, rooms } = now.current;
        rooms[inOffice ? 'documents' : 'convert'].tell(NOTHING_COPIED);
      });
    };
    document.addEventListener('paste', paste);
    const stop = core.onDrag((drag) => {
      setOver(drag.is === 'over');
      if (drag.is === 'dropped') void bring(drag.paths);
    });
    return () => {
      document.removeEventListener('paste', paste);
      stop();
    };
  }, [core, look]);

  return over;
}

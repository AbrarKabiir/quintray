import { useEffect, useRef, useState } from 'react';
import type { Core, FoundFile, Room } from '../core/core';
import { roomFor } from './route';
import type { Look } from './useLook';

const NOTHING_COPIED = 'Nothing to paste. Copy a file or a picture first.';

const FIELDS = 'input:not([type="radio"], [type="checkbox"], [type="range"])';

interface Host {
  /** Files that belong here. The room opens. */
  take: (found: FoundFile[]) => void;
  tell: (words: string) => void;
  /** One folder, when this room does something with it as a whole. */
  folder?: (path: string) => void;
  /**
   * Everything, just as it came. The library keeps folders and does not look into them here. False
   * when there is nothing for this room in it.
   */
  all?: (paths: string[]) => boolean;
}

/** Files can be dropped or pasted in every room, and find their own. True while some are held over. */
export function useBring(core: Core, look: Look, room: Room, rooms: Record<Room, Host>): boolean {
  const [over, setOver] = useState(false);
  // The listeners stay the same, and always see the newest of these.
  const now = useRef({ room, rooms });
  useEffect(() => {
    now.current = { room, rooms };
  });

  useEffect(() => {
    const bring = async (paths: string[]) => {
      const { room, rooms } = now.current;
      const { all, folder: whole } = rooms[room];
      if (all?.(paths)) return;
      // No other room knows what a calendar is.
      if (paths.every((path) => /\.ics$/i.test(path)) && rooms.study.all?.(paths)) return;
      const [folder] = whole && paths.length === 1 ? await core.folders(paths) : [];
      if (whole && folder) return whole(folder);
      const found = await look(paths);
      if (found.length > 0) now.current.rooms[roomFor(found, room)].take(found);
    };
    const paste = (event: ClipboardEvent) => {
      // Words that are pasted into a field stay there.
      if (event.target instanceof Element && event.target.matches(FIELDS)) return;
      void core.paste().then((paths) => {
        if (paths.length > 0) return bring(paths);
        const { room, rooms } = now.current;
        rooms[room].tell(NOTHING_COPIED);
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

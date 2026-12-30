import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { Core, Format, Kind } from '../core/core';
import {
  add,
  again,
  aloud,
  belt,
  canBecome,
  choose,
  chooseAll,
  elsewhere,
  engineIsBack,
  headline,
  hear,
  phase,
  type Row,
  remove,
  start,
} from './files';
import { looksTheSame, Pace } from './pace';

const NONE: readonly Row[] = [];
const CRASHED =
  'The window stopped working and was opened again. Files that were being converted were stopped. History shows them.';
const NOTHING_COPIED = 'Nothing to paste. Copy a file or a picture first.';

/** Holds the person's files while the window is open, whichever room is shown. */
export function useConvert(
  core: Core,
  folder: string | null,
  onBring: () => void,
  onFolder: (folder: string) => void,
  crashed: boolean,
) {
  const [rows, setRows] = useState(NONE);
  const [leftOut, setLeftOut] = useState(crashed ? CRASHED : '');
  const [said, setSaid] = useState(crashed ? CRASHED : '');
  const [smallest, setSmallest] = useState(false);
  const [looking, setLooking] = useState(0);
  const [over, setOver] = useState(false);
  // News can come faster than React draws, so the newest rows are kept here too.
  const now = useRef(rows);

  const change = useCallback((next: readonly Row[], note = '') => {
    const before = now.current;
    now.current = next;
    setRows(next);
    const news = aloud(before, next);
    if (note) setSaid(`${headline(next)}. ${note}`);
    else if (headline(before) !== headline(next)) setSaid('');
    else if (news) setSaid(news);
  }, []);

  const bring = useCallback(
    async (paths: string[], wish?: { kind: Kind; to: Format }) => {
      if (paths.length === 0) return;
      onBring();
      // Only a slow drive takes long enough for a word about it.
      const slow = setTimeout(() => setLooking(paths.length), 150);
      const found = await core.look(paths);
      clearTimeout(slow);
      setLooking(0);
      const next = add(now.current, found);
      setLeftOut(next.leftOut);
      change(wish ? chooseAll(next.rows, wish.kind, wish.to) : next.rows, next.leftOut);
    },
    [core, change, onBring],
  );

  const begin = useCallback(
    async ({ rows: next, wishes }: ReturnType<typeof start>, into: string | null) => {
      setLeftOut('');
      change(next);
      try {
        await core.convert(wishes.map((wish) => ({ ...wish, folder: into })));
      } catch (error) {
        const state = {
          is: 'failed',
          reason: 'The work could not start.',
          next: 'again',
          log: String(error),
        } as const;
        change(
          hear(
            now.current,
            wishes.map(({ job }) => ({ job, state })),
          ),
        );
      }
    },
    [core, change],
  );

  useEffect(() => core.onJobs((news) => change(hear(now.current, news))), [core, change]);

  useEffect(
    () =>
      core.onDrag((drag) => {
        setOver(drag.is === 'over');
        if (drag.is === 'dropped') void bring(drag.paths);
      }),
    [core, bring],
  );

  useEffect(() => {
    const paste = (event: ClipboardEvent) => {
      if (event.target instanceof HTMLInputElement) return;
      void core.paste().then((paths) => {
        if (paths.length > 0) return bring(paths);
        setLeftOut(NOTHING_COPIED);
        setSaid(NOTHING_COPIED);
      });
    };
    document.addEventListener('paste', paste);
    return () => document.removeEventListener('paste', paste);
  }, [core, bring]);

  const does = useMemo(
    () => ({
      chooseFiles: () => void core.chooseFiles().then((paths) => bring(paths)),
      /** Files that wait get this choice. If there are none, the person is asked for some. */
      want: (kind: Kind, to: Format) => {
        onBring();
        const fits = (row: Row) => row.state.is === 'waiting' && canBecome(row, kind, to);
        if (now.current.some(fits)) change(chooseAll(now.current, kind, to));
        else void core.chooseFiles().then((paths) => bring(paths, { kind, to }));
      },
      remove: (key: number) => change(remove(now.current, key)),
      choose: (key: number, to: Format) => change(choose(now.current, key, to)),
      chooseAll: (kind: Kind, to: Format) => change(chooseAll(now.current, kind, to)),
      /** After the engine was looked for and found. */
      engineIsBack: () => change(engineIsBack(now.current)),
      show: core.show,
      stop: core.cancel,
      stopAll: core.cancelAll,
      clear: () => change(NONE),
    }),
    [core, bring, change, onBring],
  );
  const startAll = () => void begin(start(now.current, smallest), folder);
  const tryAgain = useCallback(
    (key: number, to: Format) => void begin(again(now.current, key, to, smallest), folder),
    [begin, smallest, folder],
  );
  const saveElsewhere = useCallback(async () => {
    const chosen = await core.chooseFolder();
    if (!chosen) return;
    onFolder(chosen);
    void begin(elsewhere(now.current, smallest), chosen);
  }, [core, begin, smallest, onFolder]);

  const busy = phase(rows) === 'busy';
  return {
    ...{ rows, leftOut, said, smallest, looking, over, busy },
    ...{ does, startAll, tryAgain, saveElsewhere, setSmallest },
  };
}

export type Converting = ReturnType<typeof useConvert>;
export type Does = Converting['does'];

/** What the house shows of the list. It stays the same list for as long as possible. */
export function useBelt(rows: readonly Row[], busy: boolean, still: boolean) {
  const [shown, setShown] = useState(() => belt(rows));
  const pace = useRef(new Pace());

  useEffect(() => {
    const next = belt(rows);
    // Without motion a change is one frame, and there is nothing to wait for.
    const wait = pace.current.wait(performance.now(), shown, next, busy && !still);
    if (looksTheSame(shown, next)) return;
    const show = () => {
      pace.current.moved(performance.now());
      setShown(next);
    };
    if (wait === 0) return show();
    const later = setTimeout(show, wait);
    return () => clearTimeout(later);
  }, [rows, busy, still, shown]);

  return shown;
}

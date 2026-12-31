import { useCallback, useEffect, useRef, useState } from 'react';
import type { Core, Limit, Named, PackSeen, PackWords, Settings } from '../core/core';
import { again, hear, works } from '../jobs';
import { lastPart } from '../words';
import { beginPack, type Field, type Packing, type PackJob, packWish } from './pack';

interface State {
  /** The folder with the assignment. `null` when nobody packs anything. */
  root: string | null;
  seen: PackSeen | null;
  putBack: readonly string[];
  job: PackJob | null;
}
const NOTHING: State = { root: null, seen: null, putBack: [], job: null };

interface Props {
  core: Core;
  limits: readonly Limit[];
  folder: string | null;
  assignment: Settings['assignment'];
  onAssignment: (assignment: Settings['assignment']) => void;
  onOpen: () => void;
  onFolder: (folder: string) => void;
}

/** The day on this PC, as it stands in names of files. */
export const today = () => {
  const now = new Date();
  const two = (n: number) => String(n).padStart(2, '0');
  return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
};

/** An assignment: one folder, its name, and what stays at home. */
export function usePack({ core, limits, folder, assignment, ...on }: Props) {
  const { onAssignment, onOpen, onFolder } = on;
  const [state, setState] = useState(NOTHING);
  const [task, setTask] = useState('');
  const [said, setSaid] = useState('');
  /** The name of a place, "" for any size, or `null` until somebody has chosen. */
  const [place, setPlace] = useState<string | null>(null);
  const [named, setNamed] = useState<Named>({ name: null, problem: null });
  const now = useRef(state);
  const change = useCallback((part: Partial<State>) => {
    now.current = { ...now.current, ...part };
    setState(now.current);
  }, []);

  const look = useCallback(
    async (root: string, putBack: readonly string[]) => {
      const seen = await core.packList(root, [...putBack]);
      // Somebody may have chosen another folder, or put something back, in the meantime.
      if (now.current.root === root && now.current.putBack === putBack) change({ seen });
    },
    [core, change],
  );
  const open = useCallback(
    (root: string) => {
      onOpen();
      // One is packed at a time. The other folder can come after it.
      if (now.current.job && works(now.current.job)) return;
      change({ ...NOTHING, root });
      setTask(lastPart(root));
      setSaid('');
      void look(root, now.current.putBack);
    },
    [change, look, onOpen],
  );

  const places = limits.filter(({ bytes }) => bytes !== null);
  const chosen = place ?? places[0]?.name ?? '';
  const most = places.find(({ name }) => name === chosen)?.bytes ?? null;

  const { pattern, id, course, name } = assignment;
  const words: PackWords = { id, course, name, task, date: today() };
  const key = JSON.stringify(words);
  useEffect(() => {
    if (state.root === null) return;
    let isOld = false;
    void core.packName(pattern, JSON.parse(key) as PackWords).then((named) => {
      if (!isOld) setNamed(named);
    });
    return () => {
      isOld = true;
    };
  }, [core, pattern, key, state.root]);

  useEffect(
    () =>
      core.onJobs((news) => {
        const { job } = now.current;
        const [next] = job ? hear([job], news) : [];
        if (next && next !== job) change({ job: next });
      }),
    [core, change],
  );

  const send = async (job: PackJob, into: string | null) => {
    setSaid('');
    change({ job });
    try {
      await core.work(packWish(job, into));
    } catch (error) {
      const reason = 'The work could not start.';
      change({
        job: { ...job, state: { is: 'failed', reason, next: 'again', log: String(error) } },
      });
    }
  };
  const retry = (into: string | null) => {
    const [fresh] = now.current.job ? again([now.current.job], (job) => !works(job)).fresh : [];
    if (fresh) void send(fresh, into);
  };
  const putBack = (next: readonly string[]) => {
    change({ putBack: next });
    if (now.current.root) void look(now.current.root, next);
  };

  const packing: Packing | null =
    state.root === null ? null : { ...state, root: state.root, most, named };

  const does = {
    write: (field: Field, text: string) =>
      field === 'task' ? setTask(text) : onAssignment({ ...assignment, [field]: text }),
    place: setPlace,
    putBack: (path: string) => {
      putBack([...now.current.putBack, path]);
      setSaid(`${lastPart(path)} comes along now.`);
    },
    leaveOut: (path: string) => {
      putBack(now.current.putBack.filter((one) => one !== path));
      setSaid(`${lastPart(path)} stays at home again.`);
    },
    start: async () => {
      if (!packing) return;
      // Somebody can press Enter right after the last letter, before the name above has followed.
      const { name } = await core.packName(pattern, words);
      const isNew = now.current.root === packing.root && !now.current.job;
      if (name && isNew) void send(beginPack(packing, name), folder);
    },
    tryAgain: () => retry(folder),
    saveElsewhere: async () => {
      const chosen = await core.chooseFolder('save');
      if (!chosen) return;
      onFolder(chosen);
      retry(chosen);
    },
    stop: () => {
      const { job } = now.current;
      if (!job || !works(job) || job.stopping || job.job === null) return;
      change({ job: { ...job, stopping: true } });
      core.cancel(job.job);
    },
    /** The list once more. The folder may be different by now. */
    back: () => {
      change({ job: null, seen: null });
      if (now.current.root) void look(now.current.root, now.current.putBack);
    },
    close: () => change(NOTHING),
    show: core.show,
  };

  return {
    /** Files came in, and they are looked at now. But nobody loses sight of work. */
    leave: useCallback(() => {
      const { job } = now.current;
      if (!job || !works(job)) change(NOTHING);
    }, [change]),
    ...{ packing, open, does, words, pattern, places, place: chosen, said },
    busy: state.job !== null && works(state.job),
  };
}

export type Pack = ReturnType<typeof usePack>;

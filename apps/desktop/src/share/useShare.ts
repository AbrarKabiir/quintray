import { useCallback, useEffect, useRef, useState } from 'react';
import { leftOut } from '../bring/route';
import type { Look } from '../bring/useLook';
import type { Core, FoundFile, Settings } from '../core/core';
import { again, hear, works } from '../jobs';
import { type Aim, ANY, inWords, read, same } from './aim';
import {
  add,
  aloud,
  begin,
  type Desk,
  headline,
  type Parcel,
  type ParcelJob,
  phase,
  type SendWish,
  smallestOf,
  wishes,
} from './share';
import type { LimitList } from './useLimits';
import { usePack } from './usePack';

interface State {
  parcels: readonly Parcel[];
  jobs: readonly ParcelJob[];
  /** `null` until the limits are here. Then it is the first one. */
  aim: Aim | null;
  place: string | null;
  clean: boolean;
  /** Why something stays out. */
  note: string;
}

/** The example in the spec, for the moment before the limits are here. */
const TEN_MB: Aim = { bytes: 10_000_000, width: null };
const NOTHING: State = {
  ...{ parcels: [], jobs: [], aim: null, place: null },
  ...{ clean: true, note: '' },
};

interface Props {
  core: Core;
  look: Look;
  list: LimitList;
  folder: string | null;
  assignment: Settings['assignment'];
  onAssignment: (assignment: Settings['assignment']) => void;
  onOpen: () => void;
  onFolder: (folder: string) => void;
}

/** Holds what the person wants to send while the window is open, whichever room is shown. */
export function useShare({ core, look, list, folder, assignment, ...on }: Props) {
  const { onAssignment, onOpen, onFolder } = on;
  const [state, setState] = useState(NOTHING);
  const { limits, load } = list;
  /** What stands in the field while somebody writes in it, or while it makes no sense. */
  const [written, setWritten] = useState<string | null>(null);
  const [said, setSaid] = useState('');
  // News can come faster than React draws, so the newest state is kept here too.
  const now = useRef(state);

  const change = useCallback((part: Partial<State>) => {
    const before = now.current;
    const next = { ...before, ...part };
    now.current = next;
    setState(next);
    const titles = [before, next].map(({ parcels, jobs, aim }) =>
      headline(parcels, jobs, aim ?? TEN_MB),
    );
    const news = aloud(before.jobs, next.jobs);
    if (part.note) setSaid(`${titles[1]}. ${part.note}`);
    else if (titles[0] !== titles[1]) setSaid('');
    else if (news) setSaid(news);
  }, []);

  const pack = usePack({ core, limits, folder, assignment, onAssignment, onOpen, onFolder });
  const packs = pack.packing !== null;
  const isEmpty = state.parcels.length === 0 && !packs;
  useEffect(() => {
    if (!isEmpty) load();
  }, [load, isEmpty]);

  const first = limits[0];
  // The limits can be edited meanwhile. Then the place counts, and not the number of before.
  const chosen = state.aim ? limits.find(({ name }) => name === state.place) : first;
  const aim = chosen ? { bytes: chosen.bytes, width: chosen.width } : (state.aim ?? TEN_MB);
  const place = chosen?.name ?? null;

  useEffect(
    () =>
      core.onJobs((news) => {
        const jobs = hear(now.current.jobs, news);
        if (jobs !== now.current.jobs) change({ jobs });
      }),
    [core, change],
  );

  const send = useCallback(
    async (jobs: readonly ParcelJob[], fresh: readonly ParcelJob[], into: string | null) => {
      change({ jobs, note: '' });
      try {
        await core.work(wishes(fresh, into));
      } catch (error) {
        const failed = {
          is: 'failed',
          reason: 'The work could not start.',
          next: 'again',
          log: String(error),
        } as const;
        const news = fresh.flatMap(({ job }) => (job === null ? [] : [{ job, state: failed }]));
        change({ jobs: hear(now.current.jobs, news) });
      }
    },
    [core, change],
  );

  const closePack = pack.leave;
  const take = useCallback(
    (found: FoundFile[]) => {
      onOpen();
      closePack();
      const { parcels, jobs } = now.current;
      // What has ended goes into the history. New files start a new desk, with the same limit.
      const ended = phase(parcels, jobs) === 'done';
      const next = add(ended ? [] : parcels, found);
      change({
        parcels: next.parcels,
        jobs: ended ? [] : jobs,
        note: leftOut(next.refused, 'share'),
      });
    },
    [change, onOpen, closePack],
  );

  const desk: Desk = { parcels: state.parcels, aim, place, clean: state.clean };
  const wrong = written === null ? '' : read(written);

  const setAim = (aim: Aim, name?: string) => {
    setWritten(null);
    const place = name ?? limits.find((limit) => same(limit, aim))?.name ?? null;
    change({ aim: { bytes: aim.bytes, width: aim.width }, place });
  };
  const start = () => {
    const jobs = begin(desk);
    void send(
      jobs,
      jobs.filter(({ job }) => job !== null),
      folder,
    );
  };
  const retry = (
    which: (job: ParcelJob) => boolean,
    how = (job: ParcelJob) => job,
    into = folder,
  ) => {
    const { jobs, fresh } = again(now.current.jobs, (job) => which(job) && !works(job));
    const keys = new Set(fresh.map(({ key }) => key));
    void send(
      jobs.map((job) => (keys.has(job.key) ? how(job) : job)),
      fresh.map(how),
      into,
    );
  };
  const stopThose = (which: (job: ParcelJob) => boolean) => {
    const jobs = now.current.jobs.map((job) =>
      works(job) && which(job) ? { ...job, stopping: true } : job,
    );
    change({ jobs });
    for (const { job, stopping } of jobs) if (stopping && job !== null) core.cancel(job);
  };

  const does = {
    want: (wanted: SendWish) => {
      onOpen();
      if (wanted === 'pack') return void does.chooseAssignment();
      closePack();
      if (wanted === 'clean') setAim(ANY);
      const { parcels, jobs } = now.current;
      if (phase(parcels, jobs) === 'done') change({ jobs: [] });
      if (parcels.length === 0) does.chooseFiles();
    },
    chooseFiles: () =>
      void core
        .chooseFiles('share')
        .then(look)
        .then((found) => {
          if (found.length > 0) take(found);
        }),
    chooseAssignment: async () => {
      const folder = await core.chooseFolder('pack');
      if (folder) pack.open(folder);
    },
    /** A folder that is no assignment, but has files to send. */
    oneByOne: async (root: string) => take(await look([root])),
    /** A place, or a limit of one's own. */
    aim: setAim,
    /** The field. It counts as soon as it makes sense, and keeps what makes none. */
    write: (text: string) => {
      const aim = read(text);
      if (typeof aim !== 'string') setAim(aim);
      setWritten(text);
    },
    /** The field is left. What it means stands there in good order. */
    written: () => {
      if (typeof wrong !== 'string') setWritten(null);
    },
    clean: (clean: boolean) => change({ clean }),
    remove: (key: number) =>
      change({ parcels: now.current.parcels.filter((parcel) => parcel.key !== key) }),
    /** The same files, for another place. */
    back: () => change({ jobs: [], note: '' }),
    clear: () => change({ parcels: [], jobs: [], note: '' }),
    start,
    tryAgain: (key: number) => retry((job) => job.key === key),
    smallest: (key: number) => retry((job) => job.key === key, smallestOf),
    saveElsewhere: async () => {
      const chosen = await core.chooseFolder('save');
      if (!chosen) return;
      onFolder(chosen);
      const isFull = ({ state }: ParcelJob) =>
        state.is === 'failed' && state.next === 'other-folder';
      retry(isFull, undefined, chosen);
    },
    engineIsBack: () =>
      change({
        jobs: now.current.jobs.map((job) =>
          job.state.is === 'failed' && job.state.next === 'engine'
            ? { ...job, state: { ...job.state, next: 'again' } }
            : job,
        ),
      }),
    stop: (key: number) => stopThose((job) => job.key === key),
    stopAll: () => stopThose(() => true),
    show: core.show,
  };

  return {
    ...state,
    ...{ desk, limits, said, does, take },
    /** What stands in the field. */
    field: written ?? inWords(aim),
    /** What is wrong with it, or nothing. */
    wrong: typeof wrong === 'string' ? wrong : '',
    tell: useCallback((note: string) => change({ note }), [change]),
    pack,
    folder: pack.open,
    busy: pack.busy || phase(state.parcels, state.jobs) === 'busy',
  };
}

export type Share = ReturnType<typeof useShare>;

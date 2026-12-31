import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { leftOut } from '../bring/route';
import type { Look } from '../bring/useLook';
import type { Core, FoundFile, Language, OfficeFound } from '../core/core';
import { again, hear, works } from '../jobs';
import { allPages, type Place } from './pages';
import {
  add,
  aloud,
  begin,
  type Choices,
  type Desk,
  glanced,
  headline,
  move,
  moveTo,
  mustAsk,
  offers,
  type PaperJob,
  phase,
  remove,
  type Sheet,
  USUAL,
  type Wanted,
  wishes,
} from './papers';
import { asText, readingOf } from './reading';

/** So many PDFs are looked at side by side. */
const GLANCES = 3;

interface State {
  sheets: readonly Sheet[];
  jobs: readonly PaperJob[];
  /** What the person has chosen. Without a choice, the first offer counts. */
  chosen: Wanted | null;
  choices: Choices;
  /** The pages of the PDF with this key, once somebody has moved one. */
  places: { of: number; are: readonly Place[] } | null;
  /** Why something stays out, or another word that belongs under the list. */
  note: string;
}

const NOTHING: State = {
  sheets: [],
  jobs: [],
  chosen: null,
  choices: USUAL,
  places: null,
  note: '',
};

interface Props {
  core: Core;
  look: Look;
  folder: string | null;
  /** Whether Microsoft Office may be used. `null` until somebody has answered. */
  microsoft: boolean | null;
  onOpen: () => void;
  onFolder: (folder: string) => void;
  onMicrosoft: (yes: boolean) => void;
}

/** Holds the person's papers while the window is open, whichever room is shown. */
export function usePapers({ core, look, folder, microsoft, ...on }: Props) {
  const { onOpen, onFolder, onMicrosoft } = on;
  const [state, setState] = useState(NOTHING);
  const [said, setSaid] = useState('');
  /** The page of a report that is looked at. */
  const [checking, setChecking] = useState<{ job: number; at: number } | null>(null);
  const [seen, setSeen] = useState<readonly number[]>([]);
  /** The job whose words are in the clipboard. */
  const [copied, setCopied] = useState<number | null>(null);
  const [office, setOffice] = useState<OfficeFound | null>(null);
  const [languages, setLanguages] = useState<readonly Language[]>([]);
  /** The programs of Microsoft that wait for a yes, and what happens after it. */
  const [asking, setAsking] = useState<{ names: string; next: 'start' | number } | null>(null);
  // News can come faster than React draws, so the newest state is kept here too.
  const now = useRef(state);

  const change = useCallback((part: Partial<State>) => {
    const before = now.current;
    const next = { ...before, ...part };
    now.current = next;
    setState(next);
    const titles = [before, next].map(({ sheets, jobs }) => headline(sheets, jobs));
    const news = aloud(before.jobs, next.jobs);
    if (part.note) setSaid(`${titles[1]}. ${part.note}`);
    else if (titles[0] !== titles[1]) setSaid('');
    else if (news) setSaid(news);
  }, []);

  const lookAround = useCallback(() => {
    void core.office().then(setOffice);
    void core.languages().then(setLanguages);
  }, [core]);
  // Somebody may have installed Word, or added a language, since the last papers came in.
  const isEmpty = state.sheets.length === 0;
  useEffect(() => {
    if (!isEmpty) lookAround();
  }, [isEmpty, lookAround]);

  const glances = useRef<Sheet[]>([]);
  const glance = useCallback(
    async (sheets: Sheet[]) => {
      const starts = glances.current.length === 0;
      glances.current.push(...sheets);
      if (!starts) return;
      const next = async (): Promise<void> => {
        const [sheet] = glances.current;
        if (!sheet) return;
        glances.current.shift();
        // It may have been removed in the meantime.
        if (now.current.sheets.some(({ key }) => key === sheet.key)) {
          const about = await core.glance(sheet.file.path);
          const { sheets, refused } = glanced(now.current.sheets, sheet.key, about);
          const note = [now.current.note, refused].filter(Boolean).join(' ');
          change(refused ? { sheets, note } : { sheets });
        }
        return next();
      };
      await Promise.all(Array.from({ length: GLANCES }, next));
    },
    [core, change],
  );

  const take = useCallback(
    (found: FoundFile[]) => {
      onOpen();
      setAsking(null);
      setChecking(null);
      const { sheets, jobs } = now.current;
      // What has ended goes into the history. New papers start a new desk.
      const ended = phase(sheets, jobs) === 'done';
      const next = add(ended ? [] : sheets, found);
      const known = new Set(sheets.map(({ key }) => key));
      change({
        sheets: next.sheets,
        jobs: ended ? [] : jobs,
        chosen: ended ? null : now.current.chosen,
        note: leftOut(next.refused, 'documents'),
      });
      void glance(next.sheets.filter(({ key, is }) => is === 'pdf' && !known.has(key)));
    },
    [change, glance, onOpen],
  );

  useEffect(
    () =>
      core.onJobs((news) => {
        const jobs = hear(now.current.jobs, news);
        if (jobs !== now.current.jobs) change({ jobs });
      }),
    [core, change],
  );

  const send = useCallback(
    async (jobs: readonly PaperJob[], fresh: readonly PaperJob[], into: string | null) => {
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
        const news = fresh.map(({ job }) => ({ job: job ?? 0, state: failed }));
        change({ jobs: hear(now.current.jobs, news) });
      }
    },
    [core, change],
  );

  const all = useMemo(() => offers(state.sheets, office), [state.sheets, office]);
  const wanted = state.chosen && all.includes(state.chosen) ? state.chosen : (all[0] ?? 'read');
  const pdf = state.sheets.find(({ is }) => is === 'pdf');
  const count = pdf?.about?.pages ?? 0;
  const places = useMemo(
    () => (state.places?.of === pdf?.key && state.places?.are) || allPages(count),
    [state.places, pdf?.key, count],
  );
  const desk: Desk = { sheets: state.sheets, wanted, choices: state.choices, places };

  const startNow = (allowed: boolean) => {
    const jobs = begin(desk, allowed);
    if (jobs.length > 0) void send(jobs, jobs, folder);
  };
  const start = () => {
    const names = mustAsk(wanted, state.sheets, office, microsoft);
    if (names) setAsking({ names, next: 'start' });
    else startNow(microsoft === true);
  };
  const tryAgain = (key: number, allowed = microsoft === true, into = folder) => {
    const { jobs, fresh } = again(now.current.jobs, (job) => job.key === key && !works(job));
    const withYes = (job: PaperJob): PaperJob =>
      'microsoft' in job.work ? { ...job, work: { ...job.work, microsoft: allowed } } : job;
    void send(jobs.map(withYes), fresh.map(withYes), into);
  };
  const answer = (yes: boolean) => {
    const next = asking?.next;
    setAsking(null);
    // "Not now" is no answer for ever. But LibreOffice can make a PDF too, and that is one.
    if (!yes && !(wanted === 'to-pdf' && office?.libre)) return;
    onMicrosoft(yes);
    if (next === 'start') startNow(yes);
    else if (next !== undefined) tryAgain(next, yes);
  };

  const saveElsewhere = async () => {
    const chosen = await core.chooseFolder('save');
    if (!chosen) return;
    onFolder(chosen);
    const { jobs, fresh } = again(
      now.current.jobs,
      ({ state }) => state.is === 'failed' && state.next === 'other-folder',
    );
    void send(jobs, fresh, chosen);
  };

  const stopThose = (which: (job: PaperJob) => boolean) => {
    const jobs = now.current.jobs.map((job) =>
      works(job) && which(job) ? { ...job, stopping: true } : job,
    );
    change({ jobs });
    for (const { job, stopping } of jobs) if (stopping && job !== null) core.cancel(job);
  };

  const does = {
    /** Papers from Windows' own dialog. With a wish, that one is chosen for them. */
    chooseFiles: (chosen?: Wanted) =>
      void core
        .chooseFiles('documents')
        .then(look)
        .then((found) => {
          if (found.length === 0) return;
          take(found);
          if (chosen) change({ chosen });
        }),
    want: (chosen: Wanted) => {
      onOpen();
      if (phase(now.current.sheets, now.current.jobs) === 'done') change({ jobs: [] });
      if (offers(now.current.sheets, office).includes(chosen)) change({ chosen });
      else does.chooseFiles(chosen);
    },
    choose: (choices: Partial<Choices>) =>
      change({ choices: { ...now.current.choices, ...choices } }),
    place: (are: readonly Place[]) => pdf && change({ places: { of: pdf.key, are } }),
    remove: (key: number) => change({ sheets: remove(now.current.sheets, key) }),
    moveTo: (from: number, to: number) => change({ sheets: moveTo(now.current.sheets, from, to) }),
    move: (key: number, by: -1 | 1) => change({ sheets: move(now.current.sheets, key, by) }),
    /** The papers stay on the desk for the next thing. */
    back: () => change({ jobs: [], note: '' }),
    clear: () => change({ sheets: [], jobs: [], chosen: null, places: null, note: '' }),
    /** A scan that was meant for Word. */
    read: (of: readonly Sheet[]) => {
      const keys = new Set(of.map(({ key }) => key));
      const sheets = now.current.sheets.filter(({ key }) => keys.has(key));
      change({ sheets, jobs: [], chosen: 'read', note: '' });
    },
    ask: (key: number) => {
      const names = mustAsk(wanted, now.current.sheets, office, null);
      if (names) setAsking({ names, next: key });
      else lookAround();
    },
    engineIsBack: () =>
      change({
        jobs: now.current.jobs.map((job) =>
          job.state.is === 'failed' && job.state.next === 'engine'
            ? { ...job, state: { ...job.state, next: 'again' } }
            : job,
        ),
      }),
    check: setChecking,
    copy: async (job: PaperJob) => {
      const pages = readingOf(job);
      if (!pages) return;
      if (await core.copyText(asText(pages))) {
        setCopied(job.key);
        setSaid('Copied');
      } else
        change({ note: 'Windows did not let Quintray copy it. The words are in the file too.' });
    },
    /** Everything that the report names has been seen. */
    seen: (job: number) => {
      setChecking(null);
      setSeen((before) => [...before, job]);
    },
    stop: (key: number) => stopThose((job) => job.key === key),
    stopAll: () => stopThose(() => true),
    show: core.show,
  };

  return {
    ...{
      ...state,
      wanted,
      desk,
      offers: all,
      places,
      said,
      office,
      languages,
      asking,
      checking,
      seen,
      copied,
    },
    ...{ take, does, start, answer, tryAgain, saveElsewhere, lookAround },
    ...{ core, say: setSaid },
    showLanguages: core.showLanguages,
    tell: useCallback((note: string) => change({ note }), [change]),
    busy: phase(state.sheets, state.jobs) === 'busy',
  };
}

export type Papers = ReturnType<typeof usePapers>;

import type { Core, Drag, EngineId, FoundFile, JobNews, JobState, PastJob, Wish } from './core';
import { formatOfName } from './formats';

/**
 * Takes the place of the core while the page runs in a browser: for work on the look (`npm run dev`)
 * and for the screen tests. It is never part of the real app.
 *
 * `?season=summer` and `?folder=D:\New files` set what was chosen before. `?first-run`,
 * `?missing=ffmpeg` and `?history=empty` show pages that are hard to reach. With `?by-hand` nothing
 * happens until a test says so through `window.standIn`. `?clipboard=empty` has nothing to paste.
 */
const asked = new URLSearchParams(window.location.search);
const byHand = asked.has('by-hand');

const HOME = 'C:\\Users\\Sam\\Pictures\\';
const SAMPLES = ['IMG_2041.heic', 'lecture-07.mkv', 'old-camera.avi'].map((name) => HOME + name);
const SIZES: Record<string, number> = {
  'IMG_2041.heic': 3_100_000,
  'lecture-07.mkv': 812_000_000,
  'old-camera.avi': 96_000_000,
};

const calls: [string, ...unknown[]][] = [];
const jobs = new Map<number, Wish>();
const stopped = new Set<number>();
const listeners = new Set<(news: JobNews[]) => void>();
let gone = (asked.get('missing')?.split(',') ?? []) as EngineId[];
let tellDrag: (drag: Drag) => void = () => {};
let tellClosing = () => {};

function find(path: string): FoundFile {
  const name = path.split('\\').pop() ?? path;
  const file: FoundFile = {
    path,
    name,
    bytes: SIZES[name] ?? 2_400_000,
    format: formatOfName(name),
    trouble: null,
  };
  if (!name.includes('.')) return { ...file, format: null, trouble: 'folder' };
  if (name.startsWith('empty')) return { ...file, bytes: 0, format: null, trouble: 'empty' };
  return file.format ? file : { ...file, trouble: 'unknown' };
}

const ago = (days: number, hours = 0) =>
  Math.floor((Date.now() - (days * 24 + hours) * 3_600_000) / 1000);
const saved = (name: string, there = true): PastJob['end'] => ({
  is: 'done',
  path: HOME + name,
  there,
});
const PAST: [string, number, PastJob['end']][] = [
  ['IMG_2040.heic', ago(0, 1), saved('IMG_2040.jpg')],
  ['old-camera.avi', ago(0, 2), { is: 'failed', reason: 'Only 12 s of 6 min 4 s would play.' }],
  ['lecture-06.mkv', ago(1), saved('lecture-06.mp4')],
  ['lecture-05.mkv', ago(1, 1), { is: 'cancelled' }],
  ['talk.mp4', ago(17), saved('talk.mp3', false)],
];
let past: PastJob[] =
  asked.get('history') === 'empty'
    ? []
    : PAST.map(([name, ended, end], id) => ({ id, input: HOME + name, ended, end }));

function say(job: number, state: JobState): void {
  const input = jobs.get(job)?.path ?? '';
  const end: PastJob['end'] | null =
    state.is === 'done'
      ? { ...state, there: true }
      : state.is === 'failed' || state.is === 'cancelled'
        ? state
        : null;
  if (end) past = [{ id: 1000 + job, input, ended: ago(0), end }, ...past];
  for (const listener of listeners) listener([{ job, state }]);
}

const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));

/** One file after the other, like an evening with three files. */
async function pretend(wishes: Wish[]): Promise<void> {
  for (const { job, path, to } of wishes) {
    for (let share = 0; share <= 1 && !stopped.has(job); share += 0.04) {
      say(job, { is: 'running', share: find(path).bytes > 1e7 ? share : 0 });
      await wait(90);
    }
    if (stopped.has(job)) continue;
    say(job, { is: 'checking' });
    await wait(900);
    if (stopped.has(job)) continue;
    say(job, path.endsWith('.avi') && to === 'mp4' ? CUT_OFF : good(path, to));
  }
}

const CUT_OFF: JobState = {
  is: 'failed',
  reason: 'Only 12 s of 6 min 4 s would play.',
  next: 'other-format',
  log: '[avi @ 000001] Something went wrong during header parsing, tag 00dc has a bad size.',
};

const good = (path: string, to: string): JobState => ({
  is: 'done',
  path: path.replace(/[^.]+$/, to),
  proof:
    find(path).bytes > 1e7
      ? 'Checked. 48 min 12 s, sound and picture match.'
      : 'Checked. Opens at 4032 × 3024, same as the original.',
  notes: [],
});

export const core: Core = {
  start: async () => ({
    crashed: asked.has('crashed'),
    settings: {
      season: asked.get('season') === 'summer' ? 'summer' : 'winter',
      folder: asked.get('folder'),
      sound: asked.has('sound'),
      volume: 0.6,
      welcomed: !asked.has('first-run'),
    },
  }),
  look: async (paths) => paths.map(find),
  chooseFiles: async () => {
    calls.push(['chooseFiles']);
    return SAMPLES;
  },
  paste: async () => (asked.get('clipboard') === 'empty' ? [] : [`${HOME}Screenshot 41.png`]),
  convert: async (wishes) => {
    calls.push(['convert', wishes]);
    if (asked.has('broken')) throw new Error('the core is not there');
    for (const wish of wishes) jobs.set(wish.job, wish);
    if (!byHand) void pretend(wishes);
  },
  cancel: (job) => {
    calls.push(['cancel', job]);
    stopped.add(job);
    say(job, { is: 'cancelled' });
  },
  cancelAll: () => {
    calls.push(['cancelAll']);
    for (const job of jobs.keys()) {
      stopped.add(job);
      say(job, { is: 'cancelled' });
    }
  },
  show: (path) => calls.push(['show', path]),
  chooseFolder: async () => (asked.has('no-folder') ? null : 'D:\\New files'),
  save: async (settings) => {
    calls.push(['save', settings]);
    if (asked.has('broken')) throw new Error('the disk is full');
  },
  engines: async () => ({
    list: (
      [
        ['ffmpeg', '9.1'],
        ['imagemagick', '7.1.2-39'],
      ] as const
    ).map(([id, version]) => ({ id, version: gone.includes(id) ? null : version })),
    chip: gone.includes('ffmpeg') ? null : 'Intel Quick Sync',
  }),
  showLicences: () => calls.push(['showLicences']),
  history: async () => past,
  forgetHistory: async () => {
    calls.push(['forgetHistory']);
    past = [];
  },
  onJobs: (listener) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
  },
  onDrag: (listener) => {
    tellDrag = listener;
    return () => {
      tellDrag = () => {};
    };
  },
  onClosing: (listener) => {
    tellClosing = listener;
    return () => {
      tellClosing = () => {};
    };
  },
  close: () => calls.push(['close']),
  stayOpen: () => calls.push(['stayOpen']),
};

/** What a test can do to the page from outside. */
const hand = {
  calls,
  over: () => tellDrag({ is: 'over' }),
  leave: () => tellDrag({ is: 'gone' }),
  drop: (...names: string[]) =>
    tellDrag({ is: 'dropped', paths: names.map((name) => HOME + name) }),
  /** The cross of the window, while the core has work. */
  close: () => tellClosing(),
  repair: () => {
    gone = [];
  },
  /** News about the newest job for the file with this name. */
  say: (name: string, state: JobState) => {
    const job = [...jobs.values()].findLast((wish) => wish.path.endsWith(`\\${name}`))?.job;
    if (job === undefined) throw new Error(`no job for ${name}`);
    say(job, state);
  },
};

export type StandIn = typeof hand;

declare global {
  interface Window {
    standIn: StandIn;
  }
}

window.standIn = hand;

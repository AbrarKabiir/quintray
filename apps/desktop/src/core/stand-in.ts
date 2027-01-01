import type {
  Core,
  Drag,
  EngineId,
  FoundFile,
  Glance,
  JobNews,
  JobState,
  Paper,
  PaperWish,
  PastJob,
  Wish,
} from './core';
import { formatOfName } from './formats';
import { library } from './stand-in-find';
import { named, packSeen } from './stand-in-pack';
import { drawnPage, LIMITS, pretended } from './stand-in-papers';
import { attic } from './stand-in-study';

/**
 * Takes the place of the core while the page runs in a browser: for work on the look (`npm run dev`)
 * and for the screen tests. It is never part of the real app.
 *
 * `?season=summer` and `?folder=D:\New files` set what was chosen before. `?first-run`,
 * `?missing=ffmpeg` and `?history=empty` show pages that are hard to reach. With `?by-hand` nothing
 * happens until a test says so through `window.standIn`. `?clipboard=empty` has nothing to paste.
 * `?office=none` or `?office=libre` takes Microsoft Office away, and `?microsoft=yes` or `no` is the
 * answer that was given before. `?id=2211043` and `?pattern={task}` name an assignment.
 * `?folders=none` or `?folders=one` changes what the library searches. `?study=` is explained in
 * `stand-in-study.ts`.
 */
const asked = new URLSearchParams(window.location.search);
const byHand = asked.has('by-hand');

const HOME = 'C:\\Users\\Sam\\Pictures\\';
const DESK = 'C:\\Users\\Sam\\Documents\\';
const SAMPLES = ['IMG_2041.heic', 'lecture-07.mkv', 'old-camera.avi'].map((name) => HOME + name);
const SIZES: Record<string, number> = {
  'IMG_2041.heic': 3_100_000,
  'lecture-07.mkv': 812_000_000,
  'old-camera.avi': 96_000_000,
  'lab-report.pdf': 2_400_000,
  'final-report.pdf': 48_200_000,
  'beach.jpg': 14_300_000,
  'defence.mp4': 312_000_000,
  'cover.pdf': 84_000,
  'appendix.pdf': 7_900_000,
  'scan-03.pdf': 5_100_000,
  'letter.docx': 48_000,
  'marks.xlsx': 22_000,
  'slides.pptx': 3_700_000,
};
/** Everything else has 12 pages. */
const PAGES: Record<string, number> = {
  'cover.pdf': 1,
  'appendix.pdf': 28,
  'scan-03.pdf': 2,
  'book.pdf': 900,
};
const PAPERS: Record<string, Paper> = {
  pdf: 'pdf',
  docx: 'word',
  xlsx: 'excel',
  pptx: 'powerpoint',
};

const calls: [string, ...unknown[]][] = [];
const { core: shelves, tell: tellIndex } = library(asked, calls);
/** The path of the first file of each job. */
const jobs = new Map<number, string>();
const stopped = new Set<number>();
let last: PaperWish[] = [];
let limits = LIMITS;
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
    paper: PAPERS[name.split('.').pop() ?? ''] ?? null,
    trouble: null,
  };
  if (!name.includes('.')) return { ...file, format: null, trouble: 'folder' };
  if (name.startsWith('empty')) return { ...file, bytes: 0, format: null, trouble: 'empty' };
  if (name.endsWith('.doc')) return { ...file, trouble: 'old-office' };
  return file.format || file.paper ? file : { ...file, trouble: 'unknown' };
}

/** What a PDF is, its name says. */
function glance(path: string): Glance {
  const name = path.split('\\').pop() ?? '';
  if (name.startsWith('locked')) {
    const reason = 'This PDF needs a password. Save a copy without one, and bring that.';
    return { is: 'refused', reason };
  }
  return {
    is: 'opens',
    pages: PAGES[name] ?? 12,
    scan: name.startsWith('scan'),
    signed: name.startsWith('signed'),
    mayChange: !name.startsWith('guarded'),
    mayCopy: !name.startsWith('guarded'),
  };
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
  const input = jobs.get(job) ?? '';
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

async function pretendPapers(wishes: PaperWish[]): Promise<void> {
  for (const wish of wishes) {
    const { job } = wish;
    for (let share = 0; share <= 1 && !stopped.has(job); share += 0.05) {
      say(job, { is: 'running', share });
      await wait(90);
    }
    if (stopped.has(job)) continue;
    say(job, { is: 'checking' });
    await wait(900);
    if (!stopped.has(job)) say(job, pretended(wish));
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

let installed = asked.get('office') ?? 'microsoft';
const office = () => {
  const microsoft = installed === 'microsoft';
  return {
    ...{ word: microsoft, excel: microsoft, powerpoint: microsoft },
    libre: installed === 'libre',
  };
};

export const core: Core = {
  ...shelves,
  ...attic(asked, calls),
  start: async () => ({
    crashed: asked.has('crashed'),
    settings: {
      season: asked.get('season') === 'summer' ? 'summer' : 'winter',
      folder: asked.get('folder'),
      sound: asked.has('sound'),
      volume: 0.6,
      welcomed: !asked.has('first-run'),
      assignment: {
        pattern: asked.get('pattern') ?? '{id}_{course}_{task}',
        id: asked.get('id') ?? '',
        ...{ name: '', course: '' },
      },
      indexOnBattery: false,
      microsoft: { yes: true, no: false }[asked.get('microsoft') ?? ''] ?? null,
    },
  }),
  look: async (paths) => paths.map(find),
  chooseFiles: async (room) => {
    calls.push(['chooseFiles']);
    if (room === 'share') return [`${DESK}final-report.pdf`];
    if (room === 'study') return [asked.get('file') ?? `${DESK}Anki deck.txt`];
    if (room === 'find') return [`${DESK}WhatsApp Chat with Nadia.zip`];
    return room === 'documents' ? [`${DESK}lab-report.pdf`] : SAMPLES;
  },
  paste: async () => (asked.get('clipboard') === 'empty' ? [] : [`${HOME}Screenshot 41.png`]),
  convert: async (wishes) => {
    calls.push(['convert', wishes]);
    if (asked.has('broken')) throw new Error('the core is not there');
    for (const { job, path } of wishes) jobs.set(job, path);
    if (!byHand) void pretend(wishes);
  },
  work: async (wishes) => {
    calls.push(['work', wishes]);
    if (asked.has('broken')) throw new Error('the core is not there');
    for (const { job, paths } of wishes) jobs.set(job, paths[0] ?? '');
    last = wishes;
    if (!byHand) void pretendPapers(wishes);
  },
  glance: async (path) => glance(path),
  drawPages: async (path, first, count) => {
    calls.push(['drawPages', first]);
    const { pages } = { pages: 0, ...glance(path) };
    const there = Math.min(count, pages - first);
    return Array.from({ length: there }, (_, i) => drawnPage(path, first + i));
  },
  office: async () => office(),
  languages: async () => [
    { code: 'ben', name: 'Bangla' },
    { code: 'eng', name: 'English' },
  ],
  limits: async () => limits,
  saveLimits: async (all) => {
    calls.push(['saveLimits', all]);
    if (asked.has('broken')) throw 'The limits could not be saved: the drive is full.';
    limits = all;
    return limits;
  },
  resetLimits: async () => {
    calls.push(['resetLimits']);
    limits = LIMITS;
    return limits;
  },
  showLanguages: () => calls.push(['showLanguages']),
  copyText: async (text) => {
    calls.push(['copyText', text]);
    return !asked.has('no-clipboard');
  },
  cancel: (job) => {
    calls.push(['cancel', job]);
    // Office takes a moment to leave, and a test wants to see that.
    if (asked.has('slow-stop')) return;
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
  chooseFolder: async (what) => {
    if (asked.has('no-folder')) return null;
    return {
      pack: `${DESK}Lab3`,
      search: 'D:\\Lectures',
      save: 'D:\\New files',
      cards: 'D:\\Cards',
    }[what];
  },
  folders: async (paths) => paths.filter((path) => find(path).trouble === 'folder'),
  packList: async (root, putBack) => packSeen(root, putBack),
  packName: async (pattern, words) => named(pattern, words),
  save: async (settings) => {
    calls.push(['save', settings]);
    if (asked.has('broken')) throw new Error('the disk is full');
  },
  engines: async () => ({
    list: (
      [
        ['ffmpeg', '9.1'],
        ['imagemagick', '7.1.2-39'],
        ['qpdf', '12.4.4'],
        ['pdfium', '162.0.8244'],
        ['tesseract', '5.5.6'],
      ] as const
    ).map(([id, version]) => ({ id, version: gone.includes(id) ? null : version })),
    chip: gone.includes('ffmpeg') ? null : 'Intel Quick Sync',
    office: office(),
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
  /** What the index says about itself. */
  index: tellIndex,
  /** The cross of the window, while the core has work. */
  close: () => tellClosing(),
  repair: () => {
    gone = [];
    installed = 'microsoft';
  },
  /** The same as `drop`, from the folder for documents. */
  dropPapers: (...names: string[]) =>
    tellDrag({ is: 'dropped', paths: names.map((name) => DESK + name) }),
  /** The last work of the office ends well. */
  finish: () => {
    for (const wish of last) say(wish.job, pretended(wish));
  },
  /** News about the newest job for the file with this name. */
  say: (name: string, state: JobState) => {
    const job = [...jobs].findLast(([, path]) => path.endsWith(`\\${name}`))?.[0];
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

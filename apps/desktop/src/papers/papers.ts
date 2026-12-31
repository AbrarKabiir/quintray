import { isPhoto } from '../bring/route';
import type {
  Format,
  FoundFile,
  Glance,
  JobState,
  NextStep,
  OfficeFound,
  Paper,
  PaperWish,
  Work,
} from '../core/core';
import { hasEnded, nextJob, passed, type Works, works } from '../jobs';
import { howManyReady, lastPart, list, size } from '../words';
import { isChanged, kept, type Place } from './pages';

/** One file on the desk. Sheets are never changed, only replaced, so React sees what is new. */
export interface Sheet {
  key: number;
  file: FoundFile;
  is: Paper | 'photo';
  /** What a glance into a PDF has told, once it is there. */
  about: Opens | null;
}
export type Opens = Extract<Glance, { is: 'opens' }>;

/** What a person can ask for. Each one takes some of the files on the desk. */
export type Wanted =
  'to-word' | 'join' | 'pages' | 'split' | 'shrink' | 'pictures' | 'album' | 'to-pdf' | 'read';

/** Everything that can be chosen for one of them. All of it is kept while the window is open. */
export interface Choices {
  /** Shrink: photos may lose some sharpness. */
  smallest: boolean;
  /** Pictures. */
  to: Extract<Format, 'jpg' | 'png'>;
  dpi: 72 | 150 | 300;
  /** Split: so many pages each, or at certain pages. */
  cut: 'every' | 'at';
  every: number;
  at: string;
  /** Read. */
  languages: readonly string[];
  /** A PDF that looks like the scan, and not only the text. */
  searchable: boolean;
}

export const USUAL: Choices = {
  smallest: false,
  to: 'jpg',
  dpi: 150,
  cut: 'every',
  every: 1,
  at: '',
  languages: ['eng'],
  searchable: false,
};

export interface PaperJob extends Works {
  wanted: Wanted;
  /** The sheets it takes. */
  of: readonly Sheet[];
  work: Work;
  /** The person has said stop, and the core has not answered yet. */
  stopping: boolean;
}

export type Phase = 'empty' | 'ready' | 'busy' | 'done';

export function phase(sheets: readonly Sheet[], jobs: readonly PaperJob[]): Phase {
  if (jobs.some(works)) return 'busy';
  if (jobs.length > 0) return 'done';
  return sheets.length > 0 ? 'ready' : 'empty';
}

// ---- the files ----

let lastKey = 0;

/** Puts new files on the desk, each only once. `refused` belongs to another room, or to none. */
export function add(sheets: readonly Sheet[], found: readonly FoundFile[]) {
  const next = [...sheets];
  const there = new Set(sheets.map(({ file }) => file.path));
  const refused: FoundFile[] = [];
  for (const file of found) {
    const is = file.paper ?? (isPhoto(file) ? 'photo' : null);
    if (file.trouble || !is) refused.push(file);
    else if (!there.has(file.path)) {
      there.add(file.path);
      next.push({ key: ++lastKey, file, is, about: null });
    }
  }
  return { sheets: next, refused };
}

export const remove = (sheets: readonly Sheet[], key: number): Sheet[] =>
  sheets.filter((sheet) => sheet.key !== key);

/** Changes places with the one above or below. */
export function move(sheets: readonly Sheet[], key: number, by: -1 | 1): Sheet[] {
  const next = [...sheets];
  const at = next.findIndex((sheet) => sheet.key === key);
  const [one, other] = [next[at], next[at + by]];
  if (one && other) {
    next[at] = other;
    next[at + by] = one;
  }
  return next;
}

/** Puts one before another, or at the end. */
export function moveTo(sheets: readonly Sheet[], from: number, to: number): Sheet[] {
  const pulled = sheets.filter((_, i) => i === from);
  const stays = (_: Sheet, i: number) => i !== from;
  const parts = [sheets.slice(0, to), sheets.slice(to)];
  const [before = [], after = []] = [
    parts[0]?.filter(stays),
    parts[1]?.filter((_, i) => i + to !== from),
  ];
  return [...before, ...pulled, ...after];
}

export function glanced(sheets: readonly Sheet[], key: number, about: Glance) {
  const sheet = sheets.find((one) => one.key === key);
  if (!sheet) return { sheets: [...sheets], refused: '' };
  if (about.is === 'refused') {
    const refused = `Left out: ${sheet.file.name}. ${about.reason}`;
    return { sheets: remove(sheets, key), refused };
  }
  return {
    sheets: sheets.map((one) => (one.key === key ? { ...one, about } : one)),
    refused: '',
  };
}

// ---- what can be done with them ----

const NAMES: Record<Wanted, string> = {
  'to-word': 'To Word',
  join: 'Join',
  pages: 'Pages',
  split: 'Split',
  shrink: 'Shrink',
  pictures: 'Pictures',
  album: 'One PDF',
  'to-pdf': 'To PDF',
  read: 'Read a scan',
};
export const wantedName = (wanted: Wanted): string => NAMES[wanted];

const isPdf = ({ is }: Sheet) => is === 'pdf';
const isPage = ({ is }: Sheet) => is === 'photo';
const isOffice = (sheet: Sheet) => !isPdf(sheet) && !isPage(sheet);

export function takes(wanted: Wanted, sheet: Sheet): boolean {
  switch (wanted) {
    case 'album':
      return isPage(sheet);
    case 'to-pdf':
      return isOffice(sheet);
    case 'read':
      return isPdf(sheet) || isPage(sheet);
    default:
      return isPdf(sheet);
  }
}

/** Only what fits these files, the most likely first. */
export function offers(sheets: readonly Sheet[], office: OfficeFound | null): Wanted[] {
  const pdfs = sheets.filter(isPdf);
  const all: Wanted[] = [];
  if (pdfs.length === 1) all.push('to-word', 'pages', 'split', 'shrink', 'pictures', 'read');
  if (pdfs.length > 1) all.push('join', 'to-word', 'shrink', 'pictures', 'read');
  if (sheets.some(isPage)) all.push('album', 'read');
  if (sheets.some(isOffice)) all.push('to-pdf');
  // A scan has no words yet, so there is nothing to put into Word.
  const scans = pdfs.length > 0 && pdfs.every(({ about }) => about?.scan);
  const first = scans ? 'read' : null;
  const last = office && !office.word ? 'to-word' : null;
  const rank = (wanted: Wanted) => (wanted === first ? 0 : wanted === last ? 2 : 1);
  return [...new Set(all)].toSorted((a, b) => rank(a) - rank(b));
}

const APPS = { word: 'Word', excel: 'Excel', powerpoint: 'PowerPoint' } as const;
type App = keyof typeof APPS;

/** The programs of Microsoft that this needs, or could use. */
function apps(wanted: Wanted, sheets: readonly Sheet[]): App[] {
  if (wanted === 'to-word') return ['word'];
  if (wanted !== 'to-pdf') return [];
  return (Object.keys(APPS) as App[]).filter((app) => sheets.some(({ is }) => is === app));
}

/** What is not on this PC, in words, or nothing. */
export function lacks(
  wanted: Wanted,
  sheets: readonly Sheet[],
  office: OfficeFound | null,
): string {
  if (!office || (wanted === 'to-pdf' && office.libre)) return '';
  const gone = apps(wanted, sheets).filter((app) => !office[app]);
  if (gone.length === 0) return '';
  const names = list(gone.map((app) => APPS[app]));
  return wanted === 'to-word'
    ? 'This needs Microsoft Word, and it is not on this PC. Everything else works without it.'
    : `This needs Microsoft ${names} or LibreOffice, and they are not on this PC.`;
}

/**
 * Microsoft Office goes online by itself, so the person is asked before it is used the first time.
 * Returns the names of the programs to ask about, or nothing when there is no need.
 */
export function mustAsk(
  wanted: Wanted,
  sheets: readonly Sheet[],
  office: OfficeFound | null,
  allowed: boolean | null,
): string {
  if (allowed || !office) return '';
  const here = apps(wanted, sheets).filter((app) => office[app]);
  // LibreOffice does it too, and somebody has said no to the other.
  if (allowed === false && wanted === 'to-pdf' && office.libre) return '';
  return list(here.map((app) => APPS[app]));
}

// ---- cutting ----

/** "1-3, 4-12" as pages from 0, or what is wrong with it. */
export function ranges(text: string, pages: number): [number, number][] | string {
  const parts = text
    .split(/[,;]/)
    .map((part) => part.trim())
    .filter(Boolean);
  if (parts.length === 0) return 'Write which pages go together, such as 1-3, 4-12.';
  const found: [number, number][] = [];
  for (const part of parts) {
    const [, first, last = first] = /^(\d{1,6})(?:\s*[-–]\s*(\d{1,6}))?$/.exec(part) ?? [];
    if (!first) return `"${part}" is not a page or a range such as 1-3.`;
    const [from, to] = [Number(first), Number(last)];
    if (from < 1 || to > pages || from > pages) return `This PDF has the pages 1 to ${pages}.`;
    if (from > to) return `"${part}" goes backwards.`;
    found.push([from - 1, to - 1]);
  }
  return found;
}

// ---- the work ----

/** How many pages the PDFs have together. `null` while one of them is still looked at. */
function pagesOf(sheets: readonly Sheet[]): number | null {
  return sheets.reduce<number | null>(
    (sum, sheet) =>
      sum === null || (isPdf(sheet) && !sheet.about) ? null : sum + (sheet.about?.pages ?? 1),
    0,
  );
}

const pagesInWords = (n: number) => `${n} ${n === 1 ? 'page' : 'pages'}`;

/** Says what stands in the way of starting, or nothing. */
export function notYet(desk: Desk): string {
  const those = desk.sheets.filter((sheet) => takes(desk.wanted, sheet));
  const [first] = those;
  if (!first) return 'Choose something to do first.';
  switch (desk.wanted) {
    case 'pages':
      if (!isChanged(desk.places)) return 'Move, turn or leave out a page first.';
      return kept(desk.places).length === 0 ? 'Keep at least one page.' : '';
    case 'split': {
      const pages = first.about?.pages ?? 0;
      if (desk.choices.cut === 'at') {
        const found = ranges(desk.choices.at, pages);
        return typeof found === 'string' ? found : '';
      }
      return desk.choices.every >= pages && pages > 0
        ? `It has only ${pagesInWords(pages)}, so there is nothing to cut.`
        : '';
    }
    case 'read':
      return desk.choices.languages.length === 0 ? 'Choose at least one language.' : '';
    default:
      return '';
  }
}

/** Everything that decides what will happen. */
export interface Desk {
  sheets: readonly Sheet[];
  wanted: Wanted;
  choices: Choices;
  places: readonly Place[];
}

/** The jobs for what was chosen. Some take all the files at once, others one each. */
export function begin({ sheets, wanted, choices, places }: Desk, microsoft: boolean): PaperJob[] {
  const those = sheets.filter((sheet) => takes(wanted, sheet));
  const job = (of: readonly Sheet[], work: Work): PaperJob => {
    const number = nextJob();
    return { key: number, job: number, state: { is: 'queued' }, wanted, of, work, stopping: false };
  };
  const each = (work: Work) => those.map((sheet) => job([sheet], work));
  switch (wanted) {
    case 'join':
      return [job(those, { does: 'join' })];
    case 'album':
      return [job(those, { does: 'album' })];
    case 'read': {
      const { languages, searchable } = choices;
      return [job(those, { does: 'read', languages: [...languages], pdf: searchable })];
    }
    case 'pages': {
      const leaves = kept(places).map(({ page, turn }) => ({ page, turn }));
      return each({ does: 'arrange', leaves });
    }
    case 'split': {
      const parts = ranges(choices.at, those[0]?.about?.pages ?? 0);
      return choices.cut === 'at' && typeof parts !== 'string'
        ? each({ does: 'split-at', parts })
        : each({ does: 'split-every', pages: choices.every });
    }
    case 'shrink':
      return each({ does: 'shrink', smallest: choices.smallest });
    case 'pictures':
      return each({ does: 'pictures', to: choices.to, dpi: choices.dpi });
    case 'to-word':
      return each({ does: 'to-word', microsoft });
    case 'to-pdf':
      return each({ does: 'to-pdf', microsoft });
  }
}

/** The same work once more, as a new job. */
export function again(jobs: readonly PaperJob[], wanted: (job: PaperJob) => boolean) {
  const fresh: PaperJob[] = [];
  const next = jobs.map((one) => {
    if (!wanted(one)) return one;
    const job: PaperJob = { ...one, job: nextJob(), state: { is: 'queued' }, stopping: false };
    fresh.push(job);
    return job;
  });
  return { jobs: next, fresh };
}

export const wishes = (jobs: readonly PaperJob[], folder: string | null): PaperWish[] =>
  jobs.flatMap(({ job, of, work }) =>
    job === null ? [] : [{ job, paths: of.map(({ file }) => file.path), work, folder }],
  );

// ---- words ----

const KIND: Record<Sheet['is'], [string, string]> = {
  pdf: ['PDF', 'PDFs'],
  word: ['Word file', 'Word files'],
  excel: ['Excel file', 'Excel files'],
  powerpoint: ['PowerPoint file', 'PowerPoint files'],
  photo: ['photo', 'photos'],
};

/** Small, under the name of a file. */
export function sheetText(sheet: Sheet, wanted: Wanted): string {
  if (!takes(wanted, sheet)) return 'Stays out of this.';
  const { about, file, is } = sheet;
  const bytes = size(file.bytes);
  if (is !== 'pdf') return bytes;
  if (!about) return `${bytes}. Looking inside.`;
  // While they are put in order, only the pages count.
  const facts = [
    pagesInWords(about.pages) +
      (about.scan ? ', scanned' : '') +
      (wanted === 'join' ? '' : `, ${bytes}`),
  ];
  const changes = !['to-word', 'pictures', 'read'].includes(wanted);
  if (changes && !about.mayChange) facts.push('Its owner does not allow changes');
  else if (changes && about.signed) facts.push('Signed, but the new file is not');
  else if (!changes && !about.mayCopy) facts.push('Its owner does not allow copies');
  else if (wanted === 'to-word' && about.scan) facts.push('Read it first, then there are words');
  return facts.length === 1 ? (facts[0] ?? '') : `${facts.join('. ')}.`;
}

/** What will happen, in one sentence under the choices. */
export function promise(wanted: Wanted): string {
  switch (wanted) {
    case 'to-word':
      return 'You can edit it then. Quintray compares it with the PDF and says where to look.';
    case 'join':
      return 'Move them until it reads right.';
    case 'pages':
      return 'Choose a page, then move it, turn it or leave it out.';
    case 'split':
      return 'The parts go into a new folder.';
    case 'shrink':
      return 'Every page keeps its text and its size.';
    case 'pictures':
      return 'One picture for each page, in a new folder.';
    case 'album':
      return 'One photo on each page, in this order.';
    case 'to-pdf':
      return 'It looks the same on every PC and every phone.';
    case 'read':
      return 'For printed text, not for handwriting. Unclear words are marked.';
  }
}

export function mainAction(desk: Desk): string {
  const those = desk.sheets.filter((sheet) => takes(desk.wanted, sheet));
  const n = those.length;
  const pages = pagesOf(those);
  const behind = pages === null ? '' : `, ${pagesInWords(pages)}`;
  switch (desk.wanted) {
    case 'to-word':
      return n === 1 ? 'Turn it into Word' : `Turn all ${n} into Word`;
    case 'join':
      return `Join into one PDF${behind}`;
    case 'pages':
      return `Save the new PDF, ${pagesInWords(kept(desk.places).length)}`;
    case 'split': {
      const parts = ranges(desk.choices.at, pages ?? 0);
      const many =
        desk.choices.cut === 'every'
          ? Math.ceil((pages ?? 0) / desk.choices.every)
          : typeof parts === 'string'
            ? 0
            : parts.length;
      return many > 0 ? `Make ${many} ${many === 1 ? 'PDF' : 'PDFs'}` : 'Cut it';
    }
    case 'shrink':
      return n === 1 ? 'Make it smaller' : `Make all ${n} smaller`;
    case 'pictures':
      return pages === null
        ? 'Make pictures'
        : `Make ${pages} ${pages === 1 ? 'picture' : 'pictures'}`;
    case 'album':
      return `Make one PDF${behind}`;
    case 'to-pdf':
      return n === 1 ? 'Make a PDF' : `Make ${n} PDFs`;
    case 'read':
      return n === 1 ? 'Read it' : `Read all ${n}`;
  }
}

const DOING: Record<Wanted, [string, string]> = {
  'to-word': ['Making a Word file', 'Making Word files'],
  join: ['Joining your PDFs', 'Joining your PDFs'],
  pages: ['Making the new PDF', 'Making the new PDFs'],
  split: ['Cutting your PDF', 'Cutting your PDFs'],
  shrink: ['Making it smaller', 'Making them smaller'],
  pictures: ['Making pictures', 'Making pictures'],
  album: ['Making one PDF', 'Making one PDF'],
  'to-pdf': ['Making a PDF', 'Making PDFs'],
  read: ['Reading', 'Reading'],
};

const READY: Record<Wanted, string> = {
  'to-word': 'Your Word file is ready',
  join: 'Your PDF is ready',
  pages: 'Your new PDF is ready',
  split: 'Your PDFs are ready',
  shrink: 'Your smaller PDF is ready',
  pictures: 'Your pictures are ready',
  album: 'Your PDF is ready',
  'to-pdf': 'Your PDF is ready',
  read: 'Your scan, as text',
};

export function headline(sheets: readonly Sheet[], jobs: readonly PaperJob[]): string {
  switch (phase(sheets, jobs)) {
    case 'empty':
      return 'Bring your papers in';
    case 'ready': {
      const [one, other] = [...Map.groupBy(sheets, ({ is }) => is)];
      if (!one || other) return `What do your ${sheets.length} files need?`;
      const [is, those] = one;
      return those.length === 1
        ? `What does your ${KIND[is][0]} need?`
        : `What do your ${those.length} ${KIND[is][1]} need?`;
    }
    case 'busy': {
      const [first] = jobs;
      return first ? DOING[first.wanted][jobs.length > 1 ? 1 : 0] : '';
    }
    case 'done': {
      const [first] = jobs;
      if (jobs.every(({ state }) => state.is === 'cancelled')) return 'Stopped';
      if (first?.work.does === 'read' && first.work.pdf && passed(first))
        return 'Your scan can be searched now';
      return jobs.length === 1 && first && passed(first)
        ? READY[first.wanted]
        : howManyReady(jobs.filter(passed).length, jobs.length);
    }
  }
}

const folderOf = (path: string) => path.slice(0, path.lastIndexOf('\\'));

export function story(
  sheets: readonly Sheet[],
  jobs: readonly PaperJob[],
  air: string,
  folder: string | null,
): string {
  switch (phase(sheets, jobs)) {
    case 'empty':
      return 'PDFs, Word, PowerPoint, Excel and photos of pages. They never leave this PC.';
    case 'ready':
      return 'Drop more anywhere. Originals are never changed.';
    case 'busy':
      return `You can keep working. Outside, ${air} is resting too.`;
    case 'done': {
      if (!jobs.some(passed)) return 'Nothing was saved. Your originals are safe.';
      const beside = jobs.every(
        ({ of: [first], state }) =>
          state.is !== 'done' || (first && folderOf(first.file.path) === folderOf(state.path)),
      );
      const there = jobs.map(({ state }) => (state.is === 'done' ? folderOf(state.path) : ''));
      if (!folder && beside) return 'Saved next to the original.';
      return `Saved in ${lastPart(there.find(Boolean) ?? folder ?? '')}.`;
    }
  }
}

/** "lab-report.pdf", or "cover.pdf and 2 more". */
export function jobName({ of, state }: PaperJob): string {
  if (state.is === 'done') return lastPart(state.path);
  const [first] = of;
  const name = first?.file.name ?? '';
  return of.length > 1 ? `${name} and ${of.length - 1} more` : name;
}

/** The programs that cannot say how far they are. */
const SILENT: readonly Wanted[] = ['to-word', 'to-pdf'];
export const hasShare = ({ wanted }: PaperJob): boolean => !SILENT.includes(wanted);

const SAFE = 'Your originals are safe.';

export function jobText(job: PaperJob): string {
  const { state, stopping, wanted } = job;
  if (stopping && works(job)) return 'Stopping';
  switch (state.is) {
    case 'waiting':
    case 'queued':
      return 'Waiting for its turn';
    case 'running':
      if (!hasShare(job))
        return `${wanted === 'to-word' ? 'Word' : 'Office'} is at work. It cannot say how far it is.`;
      return `${Math.floor(state.share * 100)}%`;
    case 'checking':
      return 'Checking it against the original';
    case 'done':
      return [state.proof, ...state.notes].join(' ');
    case 'failed': {
      const advice = state.next === 'other-copy' ? ' If you have another copy, try that one.' : '';
      return `Not saved. ${state.reason}${advice} ${SAFE}`;
    }
    case 'cancelled':
      return `Stopped. ${SAFE}`;
  }
}

/** What helps after this failure, or `null`. */
export function nextButton(
  job: PaperJob,
): { label: string; does: 'again' | 'engine' | 'folder' | 'ask' | 'read' } | null {
  if (job.state.is === 'cancelled') return { label: 'Try again', does: 'again' };
  if (job.state.is !== 'failed') return null;
  const by: Record<NextStep, ReturnType<typeof nextButton>> = {
    again: { label: 'Try again', does: 'again' },
    engine: { label: 'What to do', does: 'engine' },
    'other-folder': { label: 'Save elsewhere', does: 'folder' },
    'ask-first': { label: 'Allow it', does: 'ask' },
    'read-scan': { label: 'Read it', does: 'read' },
    smallest: null,
    'other-format': null,
    'other-copy': null,
    none: null,
  };
  return by[job.state.next];
}

/** Jobs that have just ended while others go on. The last one is told by the title. */
export function aloud(before: readonly PaperJob[], now: readonly PaperJob[]): string {
  if (!now.some(works)) return '';
  const open = new Set(before.filter(works).map(({ key }) => key));
  return now
    .filter((job) => open.has(job.key) && hasEnded(job))
    .map((job) => (passed(job) ? `${jobName(job)} is ready.` : `${jobName(job)}: ${jobText(job)}`))
    .join(' ');
}

export type DoneState = Extract<JobState, { is: 'done' }>;

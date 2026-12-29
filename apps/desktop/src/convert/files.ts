import type { Format, FoundFile, JobNews, JobState, Kind, Wish } from '../core/core';
import { facts, formatOfName, nameOf } from '../core/formats';
import type { BeltFile } from '../scene/belt';
import type { Season } from '../scene/seasons';
import { howManyReady, lastPart, size } from '../words';

/** One file in the panel. Rows are never changed, only replaced, so React sees what is new. */
export interface Row {
  key: number;
  file: FoundFile & { format: Format };
  to: Format;
  /** The number the core gave to the job, once there is one. */
  job: number | null;
  state: { is: 'waiting' } | JobState;
}

export type Phase = 'empty' | 'ready' | 'busy' | 'done';

const WORKING = ['queued', 'running', 'checking'];
export const works = (row: Row) => WORKING.includes(row.state.is);
const waits = (row: Row) => row.state.is === 'waiting';
export const passed = (row: Row) => row.state.is === 'done';

export function phase(rows: readonly Row[]): Phase {
  if (rows.length === 0) return 'empty';
  if (rows.some(works)) return 'busy';
  return rows.some(waits) ? 'ready' : 'done';
}

// ---- adding and choosing ----

let lastKey = 0;

export function add(rows: readonly Row[], found: readonly FoundFile[]) {
  // What has ended goes into the history. New files start a new list.
  const kept = phase(rows) === 'done' ? [] : [...rows];
  const waiting = new Set(kept.filter(waits).map((row) => row.file.path));
  const refused: FoundFile[] = [];
  for (const file of found) {
    const to = file.format && facts(file.format).usual;
    if (file.trouble || !file.format || !to) refused.push(file);
    else if (!waiting.has(file.path)) {
      waiting.add(file.path);
      const row = { ...file, format: file.format };
      kept.push({ key: ++lastKey, file: row, to, job: null, state: { is: 'waiting' } });
    }
  }
  return { rows: kept, leftOut: leftOut(refused) };
}

/** For one file, and for more. */
const WHY: Record<NonNullable<FoundFile['trouble']>, [string, string]> = {
  unknown: Array(2).fill('this room only knows photos, videos and sound') as [string, string],
  folder: ['it is a folder', 'they are folders'],
  empty: ['it is empty', 'they are empty'],
  gone: ['it cannot be opened', 'they cannot be opened'],
  'too-many': Array(2).fill('500 files from folders are the most at once') as [string, string],
};

function leftOut(files: readonly FoundFile[]): string {
  const reasons = Map.groupBy(files, (file) => file.trouble ?? 'unknown');
  const parts = [...reasons].map(([trouble, those]) => {
    const names =
      those.length > 2 ? `${those.length} files` : those.map((file) => file.name).join(' and ');
    return `${names}, because ${WHY[trouble][those.length > 1 ? 1 : 0]}.`;
  });
  return parts.length > 0 ? `Left out: ${parts.join(' ')}` : '';
}

export function remove(rows: readonly Row[], key: number): Row[] {
  return rows.filter((row) => row.key !== key);
}

export function choose(rows: readonly Row[], key: number, to: Format): Row[] {
  return rows.map((row) => (row.key === key ? { ...row, to } : row));
}

/** From this many files of a kind on, one choice for all of them saves work. */
const MANY = 4;
const PLURAL: Record<Kind, string> = { picture: 'pictures', video: 'videos', sound: 'sounds' };

export interface Group {
  kind: Kind;
  name: string;
  targets: Format[];
  /** `null` when they do not all have the same one. */
  to: Format | null;
}

export function groups(rows: readonly Row[]): Group[] {
  const kinds = Map.groupBy(rows.filter(waits), (row) => facts(row.file.format).kind);
  return [...kinds]
    .filter(([, those]) => those.length >= MANY)
    .map(([kind, those]) => {
      const targets = new Set(those.flatMap((row) => facts(row.file.format).targets));
      const chosen = new Set(those.map((row) => row.to));
      return {
        kind,
        name: `All ${those.length} ${PLURAL[kind]} to`,
        targets: [...targets],
        to: chosen.size === 1 ? ([...chosen][0] ?? null) : null,
      };
    });
}

export function canBecome(row: Row, kind: Kind, to: Format): boolean {
  const from = facts(row.file.format);
  return from.kind === kind && from.targets.includes(to);
}

export function chooseAll(rows: readonly Row[], kind: Kind, to: Format): Row[] {
  return rows.map((row) => (waits(row) && canBecome(row, kind, to) ? { ...row, to } : row));
}

/** "Smallest file" only changes how a video is packed. */
export const canBeSmaller = (rows: readonly Row[]): boolean =>
  rows.some((row) => waits(row) && facts(row.to).kind === 'video');

// ---- the work ----

interface Started {
  rows: Row[];
  wishes: Omit<Wish, 'folder'>[];
}

let lastJob = 0;

/** Gives every row that `wanted` picks a job of its own. A second try is a new job. */
function startThose(
  rows: readonly Row[],
  wanted: (row: Row) => boolean,
  smallest: boolean,
): Started {
  const wishes: Started['wishes'] = [];
  const next = rows.map((row): Row => {
    if (!wanted(row)) return row;
    const job = ++lastJob;
    const packs = facts(row.to).kind === 'video';
    wishes.push({ job, path: row.file.path, to: row.to, smallest: smallest && packs });
    return { ...row, job, state: { is: 'queued' } };
  });
  return { rows: next, wishes };
}

export const start = (rows: readonly Row[], smallest: boolean): Started =>
  startThose(rows, waits, smallest);

/** Another folder helps every file that could not be saved in this one. */
export const elsewhere = (rows: readonly Row[], smallest: boolean): Started =>
  startThose(rows, ({ state }) => state.is === 'failed' && state.next === 'other-folder', smallest);

/** The engine is there again, so these files can be tried again. */
export function engineIsBack(rows: readonly Row[]): Row[] {
  return rows.map((row) =>
    row.state.is === 'failed' && row.state.next === 'engine'
      ? { ...row, state: { ...row.state, next: 'again' } }
      : row,
  );
}

export const again = (rows: readonly Row[], key: number, to: Format, smallest: boolean): Started =>
  startThose(choose(rows, key, to), (row) => row.key === key && !works(row), smallest);

const hasEnded = (row: Row) => ['done', 'failed', 'cancelled'].includes(row.state.is);

export function hear(rows: readonly Row[], news: readonly JobNews[]): Row[] {
  const latest = new Map(news.map(({ job, state }) => [job, state]));
  return rows.map((row) => {
    const state = row.job === null ? undefined : latest.get(row.job);
    return state && !hasEnded(row) ? { ...row, state } : row;
  });
}

// ---- words ----

export function headline(rows: readonly Row[]): string {
  const waiting = rows.filter(waits).length;
  const others = rows.length - waiting;
  const files = waiting === 1 ? 'file' : 'files';
  switch (phase(rows)) {
    case 'empty':
      return 'Bring something in';
    case 'ready':
      return `${waiting}${others > 0 ? ' more' : ''} ${files} to convert`;
    case 'busy':
      return others === 1 ? 'Converting your file' : `Converting ${others} files`;
    case 'done':
      return rows.every((row) => row.state.is === 'cancelled')
        ? 'Stopped'
        : howManyReady(rows.filter(passed).length, rows.length);
  }
}

export function story(rows: readonly Row[], season: Season, folder: string | null): string {
  switch (phase(rows)) {
    case 'empty':
      return 'Photos, videos, sound. They never leave this PC.';
    case 'ready':
      return 'Drop more anywhere. Originals are never changed.';
    case 'busy': {
      const air = season === 'winter' ? 'the snow' : 'the breeze';
      return `You can keep working. Outside, ${air} is resting too.`;
    }
    case 'done':
      if (!rows.some(passed)) {
        const safe = rows.length === 1 ? 'Your original is safe' : 'Your originals are safe';
        return `Nothing was saved. ${safe}.`;
      }
      return folder ? `Saved in ${lastPart(folder)}.` : nextToThem(rows);
  }
}

const folderOf = (path: string) => path.slice(0, path.lastIndexOf('\\'));

/** A pasted picture has no original on the drive, so its new file is somewhere else. */
function nextToThem(rows: readonly Row[]): string {
  const places = rows.flatMap(({ file, state }) =>
    state.is === 'done' ? [{ of: folderOf(file.path), to: folderOf(state.path) }] : [],
  );
  const away = places.find(({ of, to }) => of !== to);
  if (!away) return 'Saved next to the originals.';
  const there = `in ${lastPart(away.to)}`;
  return places.every(({ to }) => to === away.to)
    ? `Saved ${there}.`
    : `Saved next to the originals, and the pasted picture ${there}.`;
}

export function mainAction(rows: readonly Row[]): string {
  const waiting = rows.filter(waits).length;
  if (waiting > 0) {
    if (rows.length > waiting) return `Convert ${waiting} more`;
    return waiting === 1 ? 'Convert it' : `Convert all ${waiting}`;
  }
  switch (phase(rows)) {
    case 'busy':
      return stopAction(rows);
    case 'done':
      return 'Convert something else';
    default:
      return 'Choose files';
  }
}

export const stopAction = (rows: readonly Row[]): string =>
  rows.filter(works).length === 1 ? 'Stop' : 'Stop all';

const SAFE = 'Your original is safe.';

/** What has happened to one file, in words. */
export function rowText({ file, to, state }: Row): string {
  switch (state.is) {
    case 'waiting': {
      const named = formatOfName(file.name);
      const odd =
        named && named !== file.format
          ? `. The name says ${nameOf(named)}, but it is really ${nameOf(file.format)}.`
          : '';
      return size(file.bytes) + odd;
    }
    case 'queued':
      return 'Waiting for its turn';
    case 'running': {
      const share = state.share > 0 ? `, ${Math.floor(state.share * 100)}%` : '';
      return `Converting to ${nameOf(to)}${share}`;
    }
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

/** Files that have just ended while others go on. The last one is told by the title. */
export function aloud(before: readonly Row[], rows: readonly Row[]): string {
  if (phase(rows) !== 'busy') return '';
  const open = new Set(before.filter(works).map((row) => row.key));
  return rows
    .filter((row) => open.has(row.key) && hasEnded(row))
    .map((row) =>
      passed(row) ? `${row.file.name} is ready.` : `${row.file.name}: ${rowText(row)}`,
    )
    .join(' ');
}

export interface NextButton {
  label: string;
  does: 'again' | 'engine' | 'folder';
  to?: Format;
}

/** What helps after this failure. `null` when only another copy of the file would help. */
export function nextButton(row: Row): NextButton | null {
  if (row.state.is === 'cancelled') return { label: 'Try again', does: 'again' };
  if (row.state.is !== 'failed') return null;
  switch (row.state.next) {
    case 'again':
      return { label: 'Try again', does: 'again' };
    case 'engine':
      return { label: 'What to do', does: 'engine' };
    case 'other-folder':
      return { label: 'Save elsewhere', does: 'folder' };
    case 'other-format': {
      const safe: Record<Kind, Format[]> = {
        picture: ['jpg', 'png', 'webp'],
        video: ['mkv', 'mp4'],
        sound: ['wav', 'mp3'],
      };
      const can = facts(row.file.format).targets;
      const to = safe[facts(row.to).kind].find((f) => f !== row.to && can.includes(f));
      return to ? { label: `Try ${nameOf(to)}`, does: 'again', to } : null;
    }
    default:
      return null;
  }
}

// ---- the notes ----

/** Which sound the news deserves. A failure has none: the words say enough. */
export function noteFor(before: readonly Row[], rows: readonly Row[]): 'one' | 'two' | null {
  if (phase(before) !== 'busy' || !rows.some(passed)) return null;
  if (phase(rows) !== 'busy') return 'two';
  const had = new Set(before.filter(passed).map((row) => row.key));
  return rows.some((row) => passed(row) && !had.has(row.key)) ? 'one' : null;
}

// ---- the house ----

const ON_BELT: Record<Row['state']['is'], BeltFile['state']> = {
  waiting: 'waiting',
  queued: 'waiting',
  running: 'working',
  checking: 'working',
  done: 'passed',
  failed: 'failed',
  cancelled: 'waiting',
};

export function belt(rows: readonly Row[]): BeltFile[] {
  return rows.map((row) => ({
    id: String(row.key),
    state: ON_BELT[row.state.is],
    label: nameOf(passed(row) ? row.to : row.file.format),
  }));
}

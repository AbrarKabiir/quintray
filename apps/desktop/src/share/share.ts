import { isPhoto, isVideo } from '../bring/route';
import type { FoundFile, JobState, PaperWish } from '../core/core';
import { hasEnded, nextJob, passed, type Stoppable, works } from '../jobs';
import { howManyReady, lastPart, savedWhere, size } from '../words';
import { type Aim, ANY, inWords, same } from './aim';

/** One file that wants to be sent. */
export interface Parcel {
  key: number;
  file: FoundFile;
  is: 'photo' | 'video' | 'pdf';
}

/** What somebody can ask for from outside of the room. */
export type SendWish = 'fit' | 'clean' | 'pack';

/** Everything that decides what will happen. */
export interface Desk {
  parcels: readonly Parcel[];
  aim: Aim;
  /** Where it is going, such as "Email", when the limit is the one of that place. */
  place: string | null;
  /** Take out where, when and with which camera it was made. */
  clean: boolean;
}

export interface ParcelJob extends Stoppable {
  of: Parcel;
  aim: Aim;
  place: string | null;
  clean: boolean;
  orSmallest: boolean;
}

export type Phase = 'empty' | 'ready' | 'busy' | 'done';

export function phase(parcels: readonly Parcel[], jobs: readonly ParcelJob[]): Phase {
  if (jobs.some(works)) return 'busy';
  if (jobs.length > 0) return 'done';
  return parcels.length > 0 ? 'ready' : 'empty';
}

// ---- the files ----

export function kindOf(file: FoundFile): Parcel['is'] | null {
  if (file.paper === 'pdf') return 'pdf';
  if (isPhoto(file)) return 'photo';
  return isVideo(file) ? 'video' : null;
}

let lastKey = 0;

export function add(parcels: readonly Parcel[], found: readonly FoundFile[]) {
  const next = [...parcels];
  const there = new Set(parcels.map(({ file }) => file.path));
  const refused: FoundFile[] = [];
  for (const file of found) {
    const is = kindOf(file);
    if (file.trouble || !is) refused.push(file);
    else if (!there.has(file.path)) {
      there.add(file.path);
      next.push({ key: ++lastKey, file, is });
    }
  }
  return { parcels: next, refused };
}

// ---- the work ----

const isAbove = ({ file }: Parcel, { bytes }: Aim) => bytes !== null && file.bytes > bytes;
/** A PDF has no place, no camera and no width. */
const canClean = ({ is }: Parcel) => is !== 'pdf';

/** Only the core can see how wide a picture is. */
const mayShrink = (parcel: Parcel, aim: Aim) =>
  isAbove(parcel, aim) || (aim.width !== null && canClean(parcel));

export const needs = (parcel: Parcel, { aim, clean }: Pick<Desk, 'aim' | 'clean'>): boolean =>
  mayShrink(parcel, aim) || (clean && canClean(parcel));

const FITS: JobState = {
  ...{ is: 'failed', reason: 'It fits already. Send it as it is.', next: 'none' },
  ...{ fine: true, log: '' },
};

/** One job for each file. What fits already has ended before it began. */
export function begin(desk: Desk): ParcelJob[] {
  const { parcels, aim, place, clean } = desk;
  return parcels.map((of) => {
    const number = nextJob();
    const job = needs(of, desk);
    return {
      ...{ key: number, job: job ? number : null, state: job ? { is: 'queued' } : FITS },
      ...{ of, aim, place, clean: clean && canClean(of), orSmallest: false, stopping: false },
    };
  });
}

/** The same once more, but any size is better than none. */
export const smallestOf = (job: ParcelJob): ParcelJob => ({ ...job, orSmallest: true });

export const wishes = (jobs: readonly ParcelJob[], folder: string | null): PaperWish[] =>
  jobs.flatMap(({ job, of, aim, place, clean, orSmallest }) => {
    if (job === null) return [];
    const limit = same(aim, ANY) ? null : { name: place ?? inWords(aim), ...aim };
    const work = { does: 'fit', limit, clean, orSmallest } as const;
    return [{ job, paths: [of.file.path], work, folder }];
  });

/** It can be sent: there is a new file, or the old one is good enough. */
export const ready = (job: ParcelJob): boolean =>
  passed(job) || (job.state.is === 'failed' && job.state.fine === true);

const smallest = ({ state }: ParcelJob) =>
  state.is === 'failed' && state.next === 'smallest' ? state.smallest : undefined;

// ---- words ----

const KIND: Record<Parcel['is'], [string, string]> = {
  photo: ['photo', 'photos'],
  video: ['video', 'videos'],
  pdf: ['PDF', 'PDFs'],
};

function theFiles(parcels: readonly Parcel[]): string {
  const [first] = parcels;
  const alike = first && parcels.every(({ is }) => is === first.is) ? KIND[first.is] : null;
  if (parcels.length === 1) return `your ${alike?.[0] ?? 'file'}`;
  return `your ${parcels.length} ${alike?.[1] ?? 'files'}`;
}

export function headline(parcels: readonly Parcel[], jobs: readonly ParcelJob[], aim: Aim): string {
  const [only] = jobs.length === 1 ? jobs : [];
  switch (phase(parcels, jobs)) {
    case 'empty':
      return 'Bring something to send';
    case 'ready':
      return same(aim, ANY) ? `Get ${theFiles(parcels)} ready` : `Make ${theFiles(parcels)} fit`;
    case 'busy':
      if (jobs.every(({ aim }) => same(aim, ANY))) return 'Taking the place out';
      return only ? 'Making it fit' : 'Making them fit';
    case 'done':
      if (jobs.every(({ state }) => state.is === 'cancelled')) return 'Stopped';
      if (only && ready(only)) return 'Ready to send';
      if (only && smallest(only)) return 'It cannot get that small';
      return howManyReady(jobs.filter(ready).length, jobs.length);
  }
}

export function story(
  { parcels }: Pick<Desk, 'parcels'>,
  jobs: readonly ParcelJob[],
  air: string,
  folder: string | null,
): string {
  const [only] = jobs.length === 1 ? jobs : [];
  switch (phase(parcels, jobs)) {
    case 'empty':
      return 'Photos, videos and PDFs. They never leave this PC until you send them.';
    case 'ready':
      return parcels.length === 1
        ? 'Where is it going?'
        : 'Where are they going? Each one may be that large.';
    case 'busy':
      return `You can keep working. Outside, ${air} is resting too.`;
    case 'done': {
      const places = jobs.flatMap(({ of, state }) =>
        state.is === 'done' ? [{ from: of.file.path, to: state.path }] : [],
      );
      if (places.length > 0) return savedWhere(places, folder);
      if (jobs.every(ready)) return 'Nothing had to be changed.';
      if (only && smallest(only))
        return `The limit is ${inWords(only.aim)}. This is the smallest Quintray can make:`;
      return `Nothing was saved. Your ${only ? 'original is' : 'originals are'} safe.`;
    }
  }
}

/** The size of the one file, in large letters. It was measured, or there is none. */
export function weight(jobs: readonly ParcelJob[]): string {
  const [only] = jobs.length === 1 ? jobs : [];
  if (!only) return '';
  const { state, of } = only;
  const bytes = state.is === 'done' ? state.bytes : ready(only) ? of.file.bytes : smallest(only);
  return bytes ? size(bytes) : '';
}

/** Small, under the name of a file that waits. */
export function parcelText(parcel: Parcel, { aim }: Pick<Desk, 'aim'>): string {
  const bytes = size(parcel.file.bytes);
  return aim.bytes === null || mayShrink(parcel, aim) ? bytes : `${bytes}, fits already`;
}

/** Says what stands in the way of starting, or nothing. */
export function notYet(desk: Desk): string {
  const { parcels, aim } = desk;
  if (parcels.some((parcel) => needs(parcel, desk))) return '';
  if (same(aim, ANY)) return 'Choose a limit first.';
  if (aim.bytes === null) return 'This limit is a width, and a PDF has none. Choose a size.';
  return parcels.length === 1
    ? 'It fits already. Send it as it is.'
    : 'They all fit already. Send them as they are.';
}

const together = (n: number, all: number) =>
  n < all ? `${n} of ${all}` : n === 2 ? 'both' : `all ${n}`;

export function mainAction(desk: Desk): string {
  const { parcels, aim } = desk;
  const shrinks = parcels.filter((parcel) => mayShrink(parcel, aim)).length;
  if (parcels.length === 1) return shrinks > 0 ? 'Make it fit' : 'Take the place out';
  if (shrinks > 0) return `Make ${together(shrinks, parcels.length)} fit`;
  const those = parcels.filter((parcel) => needs(parcel, desk)).length;
  return `Take the place out of ${together(those, parcels.length)}`;
}

/** The new file has a new name. */
export const jobName = ({ of, state }: ParcelJob): string =>
  state.is === 'done' ? lastPart(state.path) : of.file.name;

const SAFE = 'Your original is safe.';
const AS_IT_IS = 'Send it as it is.';

export function jobText(job: ParcelJob): string {
  const { state, stopping } = job;
  if (stopping && works(job)) return 'Stopping';
  switch (state.is) {
    case 'waiting':
    case 'queued':
      return 'Waiting for its turn';
    case 'running':
      return `${Math.floor(state.share * 100)}%`;
    case 'checking':
      return 'Checking it against the original';
    case 'done':
      return [state.proof, ...state.notes].join(' ');
    case 'failed': {
      if (state.fine)
        return state.reason.includes(AS_IT_IS) ? state.reason : `${state.reason} ${AS_IT_IS}`;
      const advice = state.next === 'other-copy' ? ' If you have another copy, try that one.' : '';
      return `Not saved. ${state.reason}${advice} ${SAFE}`;
    }
    case 'cancelled':
      return `Stopped. ${SAFE}`;
  }
}

export interface NextButton {
  label: string;
  does: 'again' | 'engine' | 'folder' | 'smallest';
}

/** What helps after this failure, or `null`. */
export function nextButton(job: ParcelJob): NextButton | null {
  const { state } = job;
  if (state.is === 'cancelled') return { label: 'Try again', does: 'again' };
  if (state.is !== 'failed') return null;
  switch (state.next) {
    case 'again':
    // Nothing else can be chosen here, and a program can have a bad day.
    case 'other-format':
      return { label: 'Try again', does: 'again' };
    case 'engine':
      return { label: 'What to do', does: 'engine' };
    case 'other-folder':
      return { label: 'Save elsewhere', does: 'folder' };
    case 'smallest':
      return {
        label: state.smallest ? `Save it with ${size(state.smallest)}` : 'Save the smallest',
        does: 'smallest',
      };
    default:
      return null;
  }
}

/** Jobs that have just ended while others go on. The last one is told by the title. */
export function aloud(before: readonly ParcelJob[], now: readonly ParcelJob[]): string {
  if (!now.some(works)) return '';
  const open = new Set(before.filter(works).map(({ key }) => key));
  return now
    .filter((job) => open.has(job.key) && hasEnded(job))
    .map((job) => (passed(job) ? `${jobName(job)} is ready.` : `${jobName(job)}: ${jobText(job)}`))
    .join(' ');
}

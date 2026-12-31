import type { LeftOut, Named, PackSeen, PackWords, PaperWish } from '../core/core';
import { nextJob, passed, type Stoppable, works } from '../jobs';
import { lastPart, size } from '../words';

/** An assignment that is about to be packed, or was. */
export interface Packing {
  root: string;
  /** What is in the folder. `null` while Quintray looks through it. */
  seen: PackSeen | null;
  /** These come along although Quintray would leave them out. */
  putBack: readonly string[];
  most: number | null;
  named: Named;
  job: PackJob | null;
}

export interface PackJob extends Stoppable {
  root: string;
  name: string;
  putBack: readonly string[];
  most: number | null;
}

export type Phase = 'ready' | 'busy' | 'done';
export const packPhase = ({ job }: Pick<Packing, 'job'>): Phase =>
  !job ? 'ready' : works(job) ? 'busy' : 'done';

// ---- the name ----

/** What a pattern can ask a person for. The date is known. */
export const FIELDS = { id: 'Your id', course: 'Course', task: 'Task', name: 'Your name' } as const;
export type Field = keyof typeof FIELDS;

export function asks(pattern: string): Field[] {
  const words = [...pattern.matchAll(/\{(\w+)\}/g)].map(([, word]) => word as Field);
  return [...new Set(words)].filter((word) => word in FIELDS);
}

/** The name so far. What is missing stands there with its own name. */
export const sketch = (pattern: string, words: PackWords): string =>
  pattern.replaceAll(/\{(\w+)\}/g, (_, word: string) =>
    word in words ? words[word as keyof PackWords].trim() || word : word,
  );

// ---- the work ----

export function beginPack({ root, putBack, most }: Packing, name: string): PackJob {
  const number = nextJob();
  return {
    ...{ key: number, job: number, state: { is: 'queued' }, stopping: false },
    ...{ root, name, putBack, most },
  };
}

export const packWish = (
  { job, root, name, putBack, most }: PackJob,
  folder: string | null,
): PaperWish[] =>
  job === null
    ? []
    : [
        {
          ...{ job, paths: [root], folder },
          work: { does: 'pack', name, putBack: [...putBack], most },
        },
      ];

// ---- words ----

const many = (n: number) => `${n.toLocaleString('en')} ${n === 1 ? 'file' : 'files'}`;

export function headline({ job }: Pick<Packing, 'job'>): string {
  if (!job) return 'Pack your assignment';
  if (works(job)) return 'Packing your assignment';
  if (passed(job)) return 'Ready to hand in';
  return job.state.is === 'cancelled' ? 'Stopped' : 'Your assignment is not packed';
}

export function story(
  { root, job }: Pick<Packing, 'root' | 'job'>,
  air: string,
  folder: string | null,
): string {
  if (!job) return `From the folder ${lastPart(root)}. It stays as it is.`;
  if (works(job)) return `You can keep working. Outside, ${air} is resting too.`;
  if (!passed(job)) return 'Nothing was saved. Your folder is safe.';
  return folder ? `Saved in ${lastPart(folder)}.` : 'Saved next to the folder.';
}

/** Says what stands in the way, or nothing. */
export function notYet({ seen, named }: Pick<Packing, 'seen' | 'named'>): string {
  if (!seen) return 'Looking through the folder.';
  if (seen.is === 'refused') return seen.reason;
  if (seen.count === 0) return 'Nothing is left to pack.';
  return named.problem ?? '';
}

export const mainAction = ({ seen }: Pick<Packing, 'seen'>): string =>
  seen?.is === 'seen' && seen.count > 0 ? `Pack ${many(seen.count)}` : 'Pack it';

/** Above the list of what comes along. */
export const together = ({ count, bytes }: { count: number; bytes: number }): string =>
  `${many(count)}, ${size(bytes)} before packing`;

export const whyOut = ({ why, files, bytes }: LeftOut): string =>
  files > 1 ? `${why} ${many(files)}, ${size(bytes)}.` : why;

export function jobText({ state, stopping }: PackJob): string {
  if (stopping && state.is !== 'cancelled') return 'Stopping';
  switch (state.is) {
    case 'waiting':
    case 'queued':
      return 'Waiting for its turn';
    case 'running':
      return `${Math.floor(state.share * 100)}%`;
    case 'checking':
      return 'Unpacking it once, to compare every file';
    case 'done':
      return state.proof;
    case 'failed':
      return `Not packed. ${state.reason} Your folder is safe.`;
    case 'cancelled':
      return 'Stopped. Your folder is safe.';
  }
}

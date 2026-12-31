import type { JobNews, JobState } from './core/core';

/** Anything with work behind it: a file in the workshop, or a job in the office. */
export interface Works {
  key: number;
  /** The number that the core knows it by, once there is one. */
  job: number | null;
  state: { is: 'waiting' } | JobState;
}

const WORKING = ['queued', 'running', 'checking'];
const ENDED = ['done', 'failed', 'cancelled'];
export const works = ({ state }: Works): boolean => WORKING.includes(state.is);
export const passed = ({ state }: Works): boolean => state.is === 'done';
export const hasEnded = ({ state }: Works): boolean => ENDED.includes(state.is);

let lastJob = 0;
/** No two jobs have the same number, whichever room they belong to. */
export const nextJob = (): number => ++lastJob;

/** Work that a person can stop. */
export interface Stoppable extends Works {
  /** The person has said stop, and the core has not answered yet. */
  stopping: boolean;
}

/** The same work once more, as a new job. */
export function again<T extends Stoppable>(jobs: readonly T[], wanted: (job: T) => boolean) {
  const fresh: T[] = [];
  const next = jobs.map((one) => {
    if (!wanted(one)) return one;
    const job: T = { ...one, job: nextJob(), state: { is: 'queued' }, stopping: false };
    fresh.push(job);
    return job;
  });
  return { jobs: next, fresh };
}

/** What has ended stays as it is, whatever comes after. The same list when the news is for others. */
export function hear<T extends Works>(all: readonly T[], news: readonly JobNews[]): readonly T[] {
  const latest = new Map(news.map(({ job, state }) => [job, state]));
  const newsFor = (one: T) => (one.job === null || hasEnded(one) ? undefined : latest.get(one.job));
  if (!all.some(newsFor)) return all;
  return all.map((one) => {
    const state = newsFor(one);
    return state ? { ...one, state } : one;
  });
}

/** Which sound the news deserves. A failure has none: the words say enough. */
export function noteFor(before: readonly Works[], now: readonly Works[]): 'one' | 'two' | null {
  if (!before.some(works) || !now.some(passed)) return null;
  if (!now.some(works)) return 'two';
  const had = new Set(before.filter(passed).map(({ key }) => key));
  return now.some((one) => passed(one) && !had.has(one.key)) ? 'one' : null;
}

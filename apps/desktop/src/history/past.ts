import type { PastJob } from '../core/core';
import { formatOfName, nameOf } from '../core/formats';

export interface Day {
  day: string;
  jobs: PastJob[];
}

const DAY = 24 * 60 * 60 * 1000;
const midnight = (date: Date) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();

function nameOfDay(date: Date, now: Date): string {
  // Rounded, because a day is an hour shorter or longer when the clocks change.
  const ago = Math.round((midnight(now) - midnight(date)) / DAY);
  if (ago === 0) return 'Today';
  if (ago === 1) return 'Yesterday';
  if (ago > 1 && ago < 7) return date.toLocaleDateString('en-GB', { weekday: 'long' });
  const year = date.getFullYear() === now.getFullYear() ? undefined : 'numeric';
  return date.toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year });
}

/** The jobs come newest first, and stay that way. */
export function byDay(jobs: readonly PastJob[], now: Date): Day[] {
  const days = Map.groupBy(jobs, (job) => nameOfDay(new Date(job.ended * 1000), now));
  return [...days].map(([day, those]) => ({ day, jobs: those }));
}

export function line(end: PastJob['end']): string {
  if (end.is === 'cancelled') return 'Stopped';
  if (end.is === 'failed') return `Not saved. ${end.reason}`;
  const format = formatOfName(end.path);
  const text = format ? `Converted to ${nameOf(format)}` : 'Converted';
  return end.there ? text : `${text}. It has been moved or deleted since.`;
}

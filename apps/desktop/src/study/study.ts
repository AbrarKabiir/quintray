import type { Deadline, StudyDay, Typed } from '../core/core';

export type Grade = 1 | 2 | 3 | 4;
export const GRADES: readonly [Grade, string][] = [
  [1, 'Again'],
  [2, 'Hard'],
  [3, 'Good'],
  [4, 'Easy'],
];

const number = (n: number) => n.toLocaleString('en');
export const count = (n: number, one: string, more = `${one}s`): string =>
  `${number(n)} ${n === 1 ? one : more}`;

export function headline({ open, all }: StudyDay): string {
  if (open > 0) return `${count(open, 'card')} left today`;
  return all > 0 ? 'Done for today' : 'No cards yet';
}

/** Below the title while cards are left. */
export function story({ open, new: fresh }: StudyDay): string {
  if (fresh === 0) return `You have answered ${open === 1 ? 'it' : 'all of them'} before.`;
  if (fresh === open) return open === 1 ? 'It is a new one.' : 'All of them are new.';
  return fresh === 1 ? 'One of them is new.' : `${number(fresh)} of them are new.`;
}

/** Below the title when the day is done. */
export function done({ today, answered, next, later }: StudyDay): string {
  const parts = [];
  if (answered > 0) parts.push(`${count(answered, 'card')} answered.`);
  if (next) parts.push(`The next ones come back ${dayName(next, today)}.`);
  if (later > 0) {
    parts.push(`${count(later, 'new one waits', 'new ones wait')} for another day.`);
  }
  return parts.join(' ');
}

const DAY = 86_400_000;
/** Days have no hours here, so summer time cannot move them. */
const between = (from: string, to: string) => Math.round((Date.parse(to) - Date.parse(from)) / DAY);

/** The day on the wall of this PC, as Rust writes it. */
export function isoOf(date: Date): string {
  const two = (n: number) => String(n).padStart(2, '0');
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}

/** "tomorrow", "on Thursday", "on 12 January". Both days are written as "2027-01-31". */
export function dayName(iso: string, today: string): string {
  const days = between(today, iso);
  const near = { '-1': 'yesterday', 0: 'today', 1: 'tomorrow' }[days];
  if (near) return near;
  const say = (how: Intl.DateTimeFormatOptions) =>
    new Intl.DateTimeFormat('en-GB', { ...how, timeZone: 'UTC' }).format(new Date(iso));
  if (days > 1 && days < 7) return `on ${say({ weekday: 'long' })}`;
  const isFar = Math.abs(days) > 300;
  return `on ${say({ day: 'numeric', month: 'long', ...(isFar && { year: 'numeric' }) })}`;
}

/** When a card comes back, short enough for a button. */
export function later(days: number): string {
  if (days < 2) return days < 1 ? 'today' : 'tomorrow';
  if (days < 30) return `${days} days`;
  if (days < 60) return `${Math.round(days / 7)} weeks`;
  if (days < 547) return `${Math.round(days / 30.4)} months`;
  return `${Math.round(days / 365)} years`;
}

/** "11:59 pm" */
export function clock(time: string): string {
  if (time === '12:00') return '12 noon';
  const [hour = 0, minute = 0] = time.split(':').map(Number);
  const half = hour < 12 ? 'am' : 'pm';
  return `${hour % 12 || 12}:${String(minute).padStart(2, '0')} ${half}`;
}

/** What Enter presses after the answer is shown. */
export const usual = (right: boolean | null): Grade => (right === false ? 1 : 3);

/** "on Thursday at 11:59 pm" */
export const due = ({ day, time }: Deadline, today: string): string =>
  `${dayName(day, today)}${time ? ` at ${clock(time)}` : ''}`;

/** So many days ahead a deadline is worth a line when the cards are done. */
const SOON = 14;

/** The next one that is open, in a sentence. The list has the next one first. */
export function nextDeadline(all: readonly Deadline[], today: string): string {
  const next = all.find(({ done, over, day }) => !done && !over && between(today, day) <= SOON);
  return next ? `${next.title} is due ${due(next, today)}.` : '';
}

/** For the greeting: "3 cards and 1 deadline today." */
export function todayLine(cards: number, deadlines: number): string {
  const parts = [
    cards > 0 && count(cards, 'card'),
    deadlines > 0 && count(deadlines, 'deadline'),
  ].filter(Boolean);
  return parts.length > 0 ? `${parts.join(' and ')} today.` : '';
}

/** Zeros in front count in "00101100", and do not in "443". */
export function howTyped(answer: string): Typed {
  const text = answer.trim();
  if (/^0[01]+$/.test(text)) return 'digits';
  return /^[+-]?\d[\d,]*(\.\d+)?$/.test(text) ? 'number' : 'text';
}

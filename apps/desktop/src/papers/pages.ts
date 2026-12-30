import type { Leaf } from '../core/core';
import { list } from '../words';

/** A page of the new PDF. `page` counts from 0 and is its number in the old one, for ever. */
export interface Place extends Leaf {
  /** It stays in the list, so that it can be put back. */
  out: boolean;
}

/** The pages that somebody has chosen, by their number in the old PDF. */
export type Chosen = ReadonlySet<number>;

export const allPages = (count: number): Place[] =>
  Array.from({ length: count }, (_, page) => ({ page, turn: 0, out: false }));

export const isChanged = (places: readonly Place[]): boolean =>
  places.some(({ page, turn, out }, i) => page !== i || turn !== 0 || out);

export const kept = (places: readonly Place[]): Place[] => places.filter(({ out }) => !out);

/** Moves the chosen pages one place on. Those that are at the end already wait for the others. */
export function shift(places: readonly Place[], chosen: Chosen, by: -1 | 1): Place[] {
  const next = by < 0 ? [...places] : places.toReversed();
  for (let i = 1; i < next.length; i++) {
    const [before, here] = [next[i - 1], next[i]];
    if (before && here && chosen.has(here.page) && !chosen.has(before.page)) {
      next[i - 1] = here;
      next[i] = before;
    }
  }
  return by < 0 ? next : next.reverse();
}

/** Puts the chosen pages together before the one that is now at `to`, or at the end. */
export function bring(places: readonly Place[], chosen: Chosen, to: number): Place[] {
  const moves = ({ page }: Place) => chosen.has(page);
  const stays = (place: Place) => !moves(place);
  return [
    ...places.slice(0, to).filter(stays),
    ...places.filter(moves),
    ...places.slice(to).filter(stays),
  ];
}

const change = (places: readonly Place[], chosen: Chosen, to: (place: Place) => Partial<Place>) =>
  places.map((place) => (chosen.has(place.page) ? { ...place, ...to(place) } : place));

/** A quarter to the right. */
export const turn = (places: readonly Place[], chosen: Chosen): Place[] =>
  change(places, chosen, ({ turn }) => ({ turn: (turn + 90) % 360 }));

export const areOut = (places: readonly Place[], chosen: Chosen): boolean =>
  chosen.size > 0 && places.every(({ page, out }) => out || !chosen.has(page));

/** Leaves them out, or puts them back when all of them are out already. */
export function leaveOut(places: readonly Place[], chosen: Chosen): Place[] {
  const out = !areOut(places, chosen);
  return change(places, chosen, () => ({ out }));
}

/** From one page to another, as they lie now, whichever comes first. */
export function between(places: readonly Place[], one: number, other: number): Set<number> {
  const at = [one, other].map((page) => places.findIndex((place) => place.page === page));
  const [first = 0, last = 0] = at.toSorted((a, b) => a - b);
  return new Set(places.slice(first, last + 1).map(({ page }) => page));
}

/** "Page 3", "Pages 3 and 5", "4 pages". */
export function names(chosen: Chosen): string {
  const numbers = [...chosen].toSorted((a, b) => a - b).map((page) => String(page + 1));
  if (numbers.length > 3) return `${numbers.length} pages`;
  return `${numbers.length === 1 ? 'Page' : 'Pages'} ${list(numbers)}`;
}

const TURNED: Record<number, string> = {
  90: ', turned to the right',
  180: ', upside down',
  270: ', turned to the left',
};

/** For ears: where it is now, and what happens to it. */
export function placeName({ page, turn, out }: Place, at: number): string {
  const moved = page === at ? '' : `, now number ${at + 1}`;
  return `Page ${page + 1}${moved}${TURNED[turn] ?? ''}${out ? ', left out' : ''}`;
}

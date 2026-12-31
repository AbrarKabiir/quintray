import { type Aim, inWords } from '../share/aim';
import { size } from '../words';

/** What the post room knows about the person's files. */
export interface PostState {
  /** `null` while there is no file of theirs. Then the dial has no number. */
  limit: Aim | null;
  /** What the heaviest file weighs, once that says more than the limit. */
  weight: number | null;
  /** Every file is small enough, and checked. */
  fits: boolean;
}

export const EMPTY_POST: PostState = { limit: null, weight: null, fits: false };

/** What can be seen on the scale. */
export interface Weighed {
  /** The side of the parcel. */
  size: number;
  /** Where the needle points: 0 is the left end of the arc, 1 the right end. */
  needle: number;
  /** Where the limit is on the arc. */
  mark: number | null;
  number: string;
  unit: string;
  stamped: boolean;
}

const LEAST = 1e5;
const MOST = 1e9;
/** A parcel that waits for somebody is of medium size. */
const WAITING = 0.38;
const SMALLEST = 0.2;
const LARGEST = 0.48;

const share = (value: number, least: number, most: number) =>
  Math.min(1, Math.max(0, Math.log(value / least) / Math.log(most / least)));

/** From 100 KB to 1 GB. Each step to the right is ten times as much, so every limit has room. */
export const onDial = (bytes: number): number => share(Math.max(1, bytes), LEAST, MOST);

function place({ bytes, width }: Aim): number | null {
  if (bytes !== null) return onDial(bytes);
  return width === null ? null : share(Math.max(1, width), 100, 10_000);
}

export function weigh({ limit, weight, fits }: PostState): Weighed {
  if (!limit) {
    return { size: WAITING, needle: 0, mark: null, number: '', unit: '', stamped: false };
  }
  const mark = place(limit);
  const needle = weight === null ? (mark ?? 0) : onDial(weight);
  const both = { bytes: limit.bytes, width: limit.bytes === null ? limit.width : null };
  const text = weight === null ? (mark === null ? '' : inWords(both)) : size(weight);
  const [number = '', unit = ''] = text.split(' ');
  return {
    ...{ needle, mark, number, unit, stamped: fits },
    size: weight === null && mark === null ? WAITING : SMALLEST + needle * (LARGEST - SMALLEST),
  };
}

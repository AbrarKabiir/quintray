/** What the attic knows about the cards of today. */
export interface LearnState {
  /** What is written on the blackboard. Empty for a clean one. */
  question: string;
  /** The steps, once the answer is shown. */
  steps: readonly string[];
  /** Empty until it is shown. */
  answer: string;
  /** Cards that wait for today, and those that are done. */
  left: number;
  done: number;
  /** The card on top lies with its answer up. */
  turned: boolean;
}

export const NO_CARDS: LearnState = {
  ...{ question: '', steps: [], answer: '', left: 0, done: 0, turned: false },
};

/** So many cards wait on the desk, and so many lie on the finished pile, at most. */
export const IN_HAND = 3;
const ON_PILE = 3;
export const SLABS = IN_HAND + ON_PILE;

/** Where one of the cards on the desk belongs. */
export interface Slab {
  /** It is somebody's third card of today, or the tenth. The colour follows from it. */
  number: number;
  x: number;
  y: number;
  z: number;
  /** Turned a little to the side. */
  turn: number;
  /** 0 stands in the hand, 1 lies on the pile. */
  flat: number;
  /** 0 when there is no such card. */
  size: number;
}

/**
 * The cards around the one that is asked now: three behind it on the pile, three from it on in the
 * hand. A card keeps its slab until it falls off the pile, and then the slab is a new card.
 */
export function slabs({ left, done }: LearnState): Slab[] {
  const all = new Array<Slab>(SLABS);
  const lowest = Math.min(done, ON_PILE);
  for (let place = -ON_PILE; place < IN_HAND; place++) {
    const number = done + place;
    const isDone = place < 0;
    const level = lowest + place;
    const slab: Slab = isDone
      ? {
          ...{ number, x: 0.8, y: 0.285 + Math.max(0, level) * 0.032, z: 0.3, flat: 1 },
          turn: (mod(number, 3) - 1) * 0.12,
          size: number >= 0 ? 1 : 0,
        }
      : {
          ...{ number, x: 0.54 + place * 0.05, y: 0.385 + place * 0.035, z: 0.37 - place * 0.1 },
          ...{ turn: place * 0.08, flat: 0, size: place < left ? 1 : 0 },
        };
    all[mod(number, SLABS)] = slab;
  }
  return all;
}

const mod = (n: number, by: number) => ((n % by) + by) % by;

/** Somebody has just answered the last card of the day. Only then the cap flies. */
export const isLastOne = (before: LearnState, now: LearnState): boolean =>
  before.left > 0 && now.left === 0 && now.done > before.done;

/** Puts words into lines that are not longer than `room`, as `measure` sees them. */
export function wrap(text: string, room: number, measure: (words: string) => number): string[] {
  const lines: string[] = [];
  for (const part of text.split('\n')) {
    let line = '';
    for (const word of part.split(/\s+/).filter(Boolean)) {
      const longer = line ? `${line} ${word}` : word;
      if (measure(longer) <= room) {
        line = longer;
        continue;
      }
      if (line) lines.push(line);
      line = word;
      // One word that is longer than the board is cut where it ends.
      for (let letters = [...line]; letters.length > 1 && measure(line) > room; ) {
        let fits = letters.length - 1;
        while (fits > 1 && measure(letters.slice(0, fits).join('')) > room) fits--;
        lines.push(letters.slice(0, fits).join(''));
        letters = letters.slice(fits);
        line = letters.join('');
      }
    }
    if (line) lines.push(line);
  }
  return lines;
}

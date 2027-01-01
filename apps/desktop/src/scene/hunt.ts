/** What the library knows about a search. */
export interface HuntState {
  /** What somebody has typed, once there is an answer to it. */
  asked: string;
  /** In how many files it stands. */
  files: number;
}

export const NO_HUNT: HuntState = { asked: '', files: 0 };

/** So many books can slide out of the shelves. */
export const BOOKS = 3;

/** What can be seen there. */
export interface Hunted {
  /** On the open page, marked. Empty when nothing was found. */
  word: string;
  /** Where on the open book, from its lower left corner. The magnifying glass goes there. */
  at: readonly [number, number];
  books: number;
}

const MIDDLE = [0.5, 0.5] as const;
/** On the left page or on the right one, never in the fold. */
const COLUMNS = [0.75, 0.25];
const ROWS = [0.68, 0.51, 0.34];

/** The same word always stands in the same place, so typing it again moves nothing. */
export function hunt({ asked, files }: HuntState): Hunted {
  const word = asked.trim().replaceAll(/\s+/g, ' ');
  if (!word || files === 0) return { word: '', at: MIDDLE, books: 0 };
  let sum = 0;
  for (const letter of word.toLowerCase()) sum = (sum * 31 + (letter.codePointAt(0) ?? 0)) % 997;
  const at = [COLUMNS[sum % 2] ?? 0.25, ROWS[sum % 3] ?? 0.51] as const;
  return { word, at, books: Math.min(BOOKS, files) };
}

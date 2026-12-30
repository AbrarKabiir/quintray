import type { Triple } from './kit';

/** What the office knows about the person's papers. Without a label a sheet is blank. */
export interface DeskPaper {
  id: string;
  label: string;
  /** The name of the file, without its ending. */
  name: string;
}

export interface DeskState {
  /** What was brought, the next one first. */
  papers: readonly DeskPaper[];
  /** What came out of the work. */
  made: readonly DeskPaper[];
  /** Several have become one, so a clip holds them. */
  bound: boolean;
  /** The first one is for the scanner. */
  scans: boolean;
}

export const EMPTY_DESK: DeskState = { papers: [], made: [], bound: false, scans: false };

export interface PlacedPaper extends DeskPaper {
  at: Triple;
  /** Turned around its upright axis, and leaning to a side. */
  turn: number;
  lean: number;
}

/** How many sheets can stand there. Two more than are shown, for those that are leaving. */
export const DESK_SPACES = 5;
const SHOWN = 3;
const STANDS = 0.555;

/** The desk is never quite empty: two blank sheets wait there. */
const BLANK: DeskPaper[] = [
  { id: 'blank-pdf', label: '', name: '' },
  { id: 'blank-word', label: ' ', name: '' },
];

const put = (
  paper: DeskPaper,
  x: number,
  z: number,
  turn: number,
  lean: number,
  y = STANDS,
): PlacedPaper => ({ ...paper, at: [x, y, z], turn, lean });

/** Where each sheet stands. At most three can be seen, however many there are. */
export function placeOnDesk({ papers, made, bound, scans }: DeskState): PlacedPaper[] {
  const [first] = papers;
  if (scans && first) {
    const others = made.length > 0 ? made.slice(0, 1) : papers.slice(1, 2);
    return [
      put(first, 0.42, 0.02, 0, 0, 0.66),
      ...others.map((paper) => put(paper, -0.28, 0.2, 0.12, 0.03)),
    ];
  }
  if (bound) {
    // The new one is in front, and what it was made of is behind it.
    return [...made, ...papers]
      .slice(0, SHOWN)
      .map((paper, i) => put(paper, -0.26 + i * 0.02, 0.2 - i * 0.012, 0, 0));
  }
  const all = [...papers.slice(0, SHOWN - Math.min(made.length, 2)), ...made].slice(0, SHOWN);
  if (all.length <= 2) {
    const [one, other] = all.length === 0 ? BLANK : all;
    return [
      ...(one ? [put(one, -0.47, 0.12, 0.2, 0.04)] : []),
      ...(other ? [put(other, -0.06, 0.24, -0.04, -0.03)] : []),
    ];
  }
  return all.map((paper, i) => {
    const q = i - 1;
    return put(paper, -0.3 + q * 0.29, 0.2 + q * 0.02, -q * 0.25, -q * 0.05);
  });
}

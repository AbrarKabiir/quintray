import { INK } from './measures';

/** What the belt knows about one of the person's files. */
export interface BeltFile {
  id: string;
  state: 'waiting' | 'working' | 'passed' | 'failed';
  /** The type written on its card: the old one until it is done, then the new one. */
  label: string;
}

export interface Placed {
  id: string;
  label: string;
  colour: string;
  x: number;
  z: number;
}

const SHOWN = 3;
const PASSED = '#17633d';
const FAILED = '#a3202a';

/** Up to three cards wait on the left, one is in the machine and three stand finished on the right. */
export function placeOnBelt(files: readonly BeltFile[]): Placed[] {
  const place = (file: BeltFile, colour: string, x: number, z: number): Placed => ({
    id: file.id,
    label: file.label,
    colour,
    x,
    z,
  });
  // A file that came back stands in front, because it needs the person.
  const left = [
    ...files.filter((f) => f.state === 'failed').reverse(),
    ...files.filter((f) => f.state === 'waiting'),
  ].slice(0, SHOWN);
  const inside = files.filter((f) => f.state === 'working').slice(-1);
  const right = files.filter((f) => f.state === 'passed').slice(-SHOWN);
  return [
    ...left.map((f, i) =>
      place(f, f.state === 'failed' ? FAILED : INK, -0.4 - i * 0.12, 0.35 - i * 0.115),
    ),
    ...inside.map((f) => place(f, INK, 0, 0.1)),
    ...right.map((f, i) => place(f, PASSED, 0.64 - i * 0.12, 0.12 + i * 0.115)),
  ];
}

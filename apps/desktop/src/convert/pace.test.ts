import { describe, expect, it } from 'vitest';
import type { BeltFile } from '../scene/belt';
import { CALM, EXTRAS, HOLD, Pace } from './pace';

type State = BeltFile['state'];
const list = (...states: State[]): BeltFile[] =>
  states.map((state, i) => ({ id: String(i), state, label: 'JPG' }));

/** Lets time pass as in the page, and gives back when the house has moved, in milliseconds. */
function moves(changes: [number, BeltFile[]][], until: number): number[] {
  const pace = new Pace();
  const moved: number[] = [];
  let shown: BeltFile[] = [];
  for (let now = 0; now <= until; now += 10) {
    const next = changes.findLast(([at]) => at <= now)?.[1] ?? [];
    const busy = next.some(({ state }) => state === 'working');
    if (pace.wait(now, shown, next, busy) > 0) continue;
    if (JSON.stringify(next) === JSON.stringify(shown)) continue;
    moved.push(now);
    pace.moved(now);
    shown = next;
  }
  return moved;
}

const WAITING = list('waiting', 'waiting', 'waiting');

describe('the belt during a job', () => {
  it('moves at once when the work begins and when it ends', () => {
    const begin = list('working', 'waiting', 'waiting');
    const end = list('passed', 'passed', 'passed');
    expect(
      moves(
        [
          [0, WAITING],
          [1000, begin],
          [1300, end],
        ],
        5000,
      ),
    ).toEqual([0, 1000, 1300]);
  });

  it('shows a photo that is ready while a long video goes on', () => {
    const begin = list('working', 'working', 'waiting');
    const photo = list('passed', 'working', 'waiting');
    expect(
      moves(
        [
          [0, WAITING],
          [1000, begin],
          [1300, photo],
        ],
        60_000,
      ),
    ).toEqual([0, 1000, 1300 + CALM]);
  });

  it('rests during a batch of quick files', () => {
    const batch = Array.from({ length: 400 }, (_, i): [number, BeltFile[]] => [
      i * 100,
      list(...Array<State>(i).fill('passed'), ...Array<State>(400 - i).fill('working')),
    ]);
    expect(moves(batch, 39_000)).toEqual([0, HOLD]);
  });

  it('does not follow one short clip after the other for ever', () => {
    const clips = Array.from({ length: 30 }, (_, i): [number, BeltFile[]] => [
      i * 3000,
      list(...Array<State>(i).fill('passed'), 'working', ...Array<State>(29 - i).fill('waiting')),
    ]);
    const all = moves(clips, 85_000);
    expect(all.filter((at) => at < HOLD)).toHaveLength(1 + EXTRAS);
    expect(all.length).toBeLessThanOrEqual(1 + EXTRAS + 85_000 / HOLD);
  });

  it('never waits with files that the person added', () => {
    const more = [...WAITING, ...list('waiting')];
    expect(
      moves(
        [
          [0, WAITING],
          [500, more],
        ],
        3000,
      ),
    ).toEqual([0, 500]);
  });
});

import { describe, expect, it } from 'vitest';
import { IN_HAND, isLastOne, type LearnState, NO_CARDS, SLABS, slabs, wrap } from './learn';

const day = (left: number, done: number): LearnState => ({ ...NO_CARDS, left, done });
const seen = (state: LearnState) => slabs(state).filter(({ size }) => size > 0);

describe('the cards on the desk', () => {
  it('are as many as there are, and never more than there is room for', () => {
    expect(seen(day(0, 0))).toHaveLength(0);
    expect(seen(day(2, 0))).toHaveLength(2);
    expect(seen(day(2, 1))).toHaveLength(3);
    expect(seen(day(500, 80))).toHaveLength(SLABS);
    expect(slabs(day(0, 0)).filter(Boolean)).toHaveLength(SLABS);
  });

  it('keep their slab, so that an answered one goes to the pile and nothing else jumps', () => {
    const before = slabs(day(5, 4));
    const after = slabs(day(4, 5));
    const moved = before.flatMap(({ number, flat }, i) =>
      after[i]?.number === number && after[i]?.flat !== flat ? [number] : [],
    );
    expect(moved).toEqual([4]);
    // The lowest card of the pile is the only one that becomes another.
    const others = before.filter(({ number }, i) => after[i]?.number !== number);
    expect(others.map(({ number }) => number)).toEqual([1]);
  });

  it('lie on each other on the pile, from below', () => {
    const pile = (done: number) =>
      seen(day(0, done))
        .toSorted((a, b) => a.number - b.number)
        .map(({ y }) => Number(y.toFixed(3)));
    expect(pile(1)).toEqual([0.285]);
    expect(pile(2)).toEqual([0.285, 0.317]);
    expect(pile(9)).toEqual([0.285, 0.317, 0.349]);
  });

  it('stand in the hand one behind the other', () => {
    const hand = seen(day(9, 7)).filter(({ flat }) => flat === 0);
    expect(hand).toHaveLength(IN_HAND);
    const [first, second] = hand.toSorted((a, b) => a.number - b.number);
    expect(first?.number).toBe(7);
    expect(second?.z).toBeLessThan(first?.z ?? 0);
  });
});

it('the cap flies for the last answer of the day, and for nothing else', () => {
  expect(isLastOne(day(1, 2), day(0, 3))).toBe(true);
  expect(isLastOne(day(2, 1), day(1, 2))).toBe(false);
  // The app starts on a day that is done, or the last card was deleted.
  expect(isLastOne(day(0, 3), day(0, 3))).toBe(false);
  expect(isLastOne(day(1, 2), day(0, 2))).toBe(false);
});

describe('chalk', () => {
  const measure = (words: string) => [...words].length;
  it('goes into lines between words', () => {
    expect(wrap('What is a deadlock?', 10, measure)).toEqual(['What is a', 'deadlock?']);
    expect(wrap('a\nb  c', 10, measure)).toEqual(['a', 'b c']);
    expect(wrap('', 10, measure)).toEqual([]);
  });
  it('cuts a word that is longer than the board', () => {
    expect(wrap('see 01000001101', 5, measure)).toEqual(['see', '01000', '00110', '1']);
    // Nothing is narrow enough, and it ends all the same.
    expect(wrap('abc', 0, measure)).toEqual(['a', 'b', 'c']);
  });
});

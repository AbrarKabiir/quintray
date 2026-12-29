import { describe, expect, it } from 'vitest';
import { AWAY_AFTER, Rest } from './rest';

const here = { focused: true, visible: true, busy: false, still: false };

/** Seconds until the air stands still, stepping 30 times a second. */
function secondsToStop(rest: Rest, now: number, state: typeof here): number {
  let time = 0;
  while (rest.step(1 / 30, now + time * 1000, state) > 0) {
    time += 1 / 30;
    if (time > 60) return Number.POSITIVE_INFINITY;
  }
  return time;
}

describe('when the air moves', () => {
  it('moves while the person is there', () => {
    const rest = new Rest(0);
    rest.touch(1000);
    let flow = 0;
    for (let i = 0; i < 120; i++) flow = rest.step(1 / 30, 1000 + i * 33, here);
    expect(flow).toBeGreaterThan(0.95);
  });

  it('rests 45 seconds after the last input', () => {
    const rest = new Rest(1);
    rest.touch(0);
    expect(rest.wanted(AWAY_AFTER - 1, here)).toBe(true);
    expect(rest.wanted(AWAY_AFTER, here)).toBe(false);
    expect(AWAY_AFTER).toBe(45_000);
  });

  it.each([
    ['the window loses focus', { ...here, focused: false }],
    ['the window is hidden', { ...here, visible: false }],
    ['a job runs', { ...here, busy: true }],
  ])('eases to a stop within 5 seconds when %s', (_, state) => {
    const rest = new Rest(1);
    rest.touch(0);
    const seconds = secondsToStop(rest, 0, state);
    expect(seconds).toBeGreaterThan(2);
    expect(seconds).toBeLessThan(5);
  });

  it('never moves when Windows asks for reduced motion', () => {
    const rest = new Rest(1);
    rest.touch(0);
    expect(rest.step(1 / 30, 0, { ...here, still: true })).toBe(0);
  });
});

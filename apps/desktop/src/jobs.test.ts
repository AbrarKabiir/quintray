import { describe, expect, it } from 'vitest';
import type { JobState } from './core/core';
import { hear, nextJob, noteFor, type Works } from './jobs';

const done: JobState = { is: 'done', path: 'C:\\Photos\\a.jpg', proof: 'Checked.', notes: [] };
const failed: JobState = { is: 'failed', reason: 'Damaged.', next: 'other-copy', log: '' };
const checking: JobState = { is: 'checking' };
const one = (key: number, state: Works['state']): Works => ({ key, job: key + 70, state });

describe('news from the core', () => {
  it('reaches the right row and leaves the others as they are', () => {
    const list = [one(1, { is: 'queued' }), one(2, { is: 'queued' })];
    const next = hear(list, [{ job: 72, state: done }]);
    expect(next[1]?.state).toEqual(done);
    // The same object, so React does not draw it again.
    expect(next[0]).toBe(list[0]);
  });

  it('does not bring back a job that has ended', () => {
    const ended = [one(1, done)];
    expect(hear(ended, [{ job: 71, state: checking }])).toBe(ended);
  });

  it('changes nothing in a room that it is not for', () => {
    const list = [one(1, checking), { key: 2, job: null, state: { is: 'waiting' } } as const];
    expect(hear(list, [{ job: 99, state: done }])).toBe(list);
  });
});

it('no two jobs have the same number', () => {
  expect(nextJob()).toBeLessThan(nextJob());
});

describe('which note is heard', () => {
  const [a, b] = [checking, checking].map((state, key) => one(key, state)) as [Works, Works];

  it('is one for a file that passed, and two for the end', () => {
    expect(noteFor([a, b], [one(0, done), b])).toBe('one');
    expect(noteFor([one(0, done), b], [one(0, done), one(1, done)])).toBe('two');
    // One of them is ready, so the end is still good news.
    expect(noteFor([one(0, done), b], [one(0, done), one(1, failed)])).toBe('two');
  });

  it('is none when there is nothing to be glad about', () => {
    expect(noteFor([a, b], [one(0, failed), b])).toBe(null);
    expect(noteFor([a], [one(0, failed)])).toBe(null);
    expect(noteFor([a], [one(0, { is: 'cancelled' })])).toBe(null);
    expect(noteFor([one(0, done)], [])).toBe(null);
    expect(noteFor([], [one(0, { is: 'waiting' })])).toBe(null);
  });
});

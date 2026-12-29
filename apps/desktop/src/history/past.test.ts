import { describe, expect, it } from 'vitest';
import type { PastJob } from '../core/core';
import { byDay, line } from './past';

const NOW = new Date(2026, 11, 29, 19, 30);
const at = (...when: [number, number, number, number?]) =>
  new Date(when[0], when[1] - 1, when[2], when[3] ?? 12).getTime() / 1000;
const job = (ended: number, over: Partial<PastJob> = {}): PastJob => ({
  id: ended,
  input: 'C:\\Photos\\a.heic',
  ended,
  end: { is: 'done', path: 'C:\\Photos\\a.jpg', there: true },
  ...over,
});

describe('past jobs', () => {
  it('stand under the day on which they ended', () => {
    const days = byDay(
      [
        job(at(2026, 12, 29, 19)),
        job(at(2026, 12, 29, 0)),
        job(at(2026, 12, 28, 23)),
        job(at(2026, 12, 25)),
        job(at(2026, 12, 20)),
        job(at(2025, 12, 29)),
      ],
      NOW,
    );
    expect(days.map(({ day, jobs }) => [day, jobs.length])).toEqual([
      ['Today', 2],
      ['Yesterday', 1],
      ['Friday', 1],
      ['20 December', 1],
      ['29 December 2025', 1],
    ]);
  });

  it('are not confused by a clock that was set back', () => {
    expect(byDay([job(at(2026, 12, 31))], NOW)[0]?.day).toBe('31 December');
  });

  it('say what became of the file', () => {
    expect(line(job(at(2026, 12, 29)).end)).toBe('Converted to JPG');
    expect(line({ is: 'done', path: 'C:\\Photos\\a.jpg', there: false })).toBe(
      'Converted to JPG. It has been moved or deleted since.',
    );
    expect(line({ is: 'failed', reason: 'This file is damaged or cut off.' })).toBe(
      'Not saved. This file is damaged or cut off.',
    );
    expect(line({ is: 'cancelled' })).toBe('Stopped');
  });
});

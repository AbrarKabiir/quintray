import { describe, expect, it } from 'vitest';
import type { Report } from '../core/core';
import { checkThem, kept, percent, why } from './report';

const report = (over: Partial<Report> = {}): Report => ({
  pages: [12, 12],
  words: [4002, 3921],
  pictures: [7, 7],
  tables: 3,
  lookAt: [],
  ...over,
});
const look = (page: number, missing = 0) => ({ page, missing, words: [] });

describe('what was kept', () => {
  it('is said in numbers that can be compared', () => {
    expect(kept(report()).map(({ name, words }) => `${name}: ${words}`)).toEqual([
      'Pages: 12 of 12',
      'Words: 98%',
      'Pictures: 7 of 7',
      'Tables: 3 in Word',
    ]);
    // Nothing is said about what is not there.
    expect(kept(report({ pictures: [0, 0], tables: 0 })).map(({ name }) => name)).toEqual([
      'Pages',
      'Words',
    ]);
    expect(kept(report({ pages: [12, 14] }))[0]).toMatchObject({
      words: '14, the PDF has 12',
      share: 1,
    });
  });

  it('never claims more than is true', () => {
    expect(percent(9999, 10_000)).toBe(99);
    expect(percent(1, 10_000)).toBe(1);
    expect(percent(10_000, 10_000)).toBe(100);
    expect(percent(0, 0)).toBe(100);
    expect(percent(0, 5)).toBe(0);
  });
});

describe('what should be looked at', () => {
  it('names the pages while there are few', () => {
    expect(checkThem(report({ lookAt: [look(6)] }))).toBe('Check page 6');
    expect(checkThem(report({ lookAt: [look(6), look(9)] }))).toBe('Check pages 6 and 9');
    expect(checkThem(report({ lookAt: [1, 2, 3, 4].map((n) => look(n)) }))).toBe('Check 4 pages');
  });

  it('says why', () => {
    expect(why(look(6, 81))).toBe('81 words are missing or changed in Word.');
    expect(why(look(6, 1))).toBe('1 word is missing or changed in Word.');
    expect(why(look(6))).toBe('It looks different in Word. Compare the two.');
  });
});

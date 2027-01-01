import { describe, expect, it } from 'vitest';
import { BOOKS, hunt, NO_HUNT } from './hunt';

describe('the library at work', () => {
  it('shows nothing before somebody searches', () => {
    expect(hunt(NO_HUNT)).toEqual({ word: '', at: [0.5, 0.5], books: 0 });
    expect(hunt({ asked: '   ', files: 4 }).word).toBe('');
  });

  it('no match, no books, and no word on the page', () => {
    expect(hunt({ asked: 'dedlock', files: 0 })).toEqual({ word: '', at: [0.5, 0.5], books: 0 });
  });

  it('one book for each file, and never more than there is room for', () => {
    const books = [1, 2, 3, 400].map((files) => hunt({ asked: 'fork', files }).books);
    expect(books).toEqual([1, 2, BOOKS, BOOKS]);
  });

  it('the same word stands in the same place, whatever its letters look like', () => {
    const at = (asked: string) => hunt({ asked, files: 1 }).at;
    expect(at('Deadlock')).toEqual(at('deadlock '));
    // Different words move the glass, at least now and then.
    const places = ['fork', 'paging', 'subnet', 'ডেডলক', 'tree', 'safe state'].map(String);
    expect(new Set(places.map((word) => at(word).join())).size).toBeGreaterThan(2);
  });

  it('the glass never leaves the page or lies in the fold', () => {
    for (let i = 0; i < 200; i++) {
      const [x, y] = hunt({ asked: `word ${i}`, files: 1 }).at;
      expect(Math.abs(x - 0.5)).toBeGreaterThan(0.2);
      expect(y).toBeGreaterThan(0.3);
      expect(y).toBeLessThan(0.7);
    }
  });
});

import { describe, expect, it } from 'vitest';
import { howManyReady, size } from './words';

describe('how many files are ready', () => {
  it('says it in a plain sentence', () => {
    expect(howManyReady(3, 3)).toBe('All 3 files are ready');
    expect(howManyReady(2, 3)).toBe('2 of 3 are ready');
    expect(howManyReady(1, 3)).toBe('1 of 3 is ready');
  });

  it('does not count one file', () => {
    expect(howManyReady(1, 1)).toBe('Your file is ready');
    expect(howManyReady(0, 1)).toBe('Your file is not ready');
  });

  it('says both for two', () => {
    expect(howManyReady(2, 2)).toBe('Both files are ready');
    expect(howManyReady(0, 2)).toBe('Neither file is ready');
  });

  it('says none, not zero', () => {
    expect(howManyReady(0, 3)).toBe('None of the 3 are ready');
  });
});

describe('sizes', () => {
  it('are short, and the same as in the messages of the core', () => {
    expect([999, 3_250_000, 812_000_000, 1_500, 4_700_000_000].map(size)).toEqual([
      '999 bytes',
      '3.2 MB',
      '812 MB',
      '1.5 KB',
      '4.7 GB',
    ]);
  });
});

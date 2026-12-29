import { describe, expect, it } from 'vitest';
import { howManyReady } from './words';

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

  it('says none, not zero', () => {
    expect(howManyReady(0, 3)).toBe('None of the 3 are ready');
  });
});

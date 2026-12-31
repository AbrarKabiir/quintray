import { describe, expect, it } from 'vitest';
import { ANY, aimAt, inWords, LAST, read, same, stepOf } from './aim';

const size = (bytes: number) => ({ bytes, width: null });

describe('a limit as it is written', () => {
  it('is read the way people write it', () => {
    expect(read('10 MB')).toEqual(size(10_000_000));
    expect(read(' 1.25gb ')).toEqual(size(1_250_000_000));
    expect(read('800 kb')).toEqual(size(800_000));
    // Nobody who writes 10 means ten bytes.
    expect(read('10')).toEqual(size(10_000_000));
    expect(read('1080 px')).toEqual({ bytes: null, width: 1080 });
    expect(read('8 MB, 2048 pixels wide')).toEqual({ bytes: 8_000_000, width: 2048 });
    expect(read('any size')).toEqual(ANY);
  });

  it('says what is wrong with it, and how to write it', () => {
    for (const text of ['', 'ten', '10 cats', '-5 MB', '1.2.3 MB', '5 MB, 6 MB', '10 MB,']) {
      expect(read(text), text).toBe('Write a size, such as 10 MB, or a width, such as 1080 px.');
    }
    expect(read('9 kb')).toBe('No file is that small. 10 KB is the least.');
    expect(read('15 px')).toBe('No picture is that narrow. 16 pixels are the least.');
    expect(read('0')).toContain('No file is that small');
    expect(read('5000 GB')).toBe('That is more than any place takes. Write "any size" instead.');
  });

  it('is shown so that it can be read again', () => {
    for (const text of ['10 MB', '1.25 GB', '290 KB', '1080 px', '8 MB, 2048 px', 'any size']) {
      const aim = read(text);
      if (typeof aim === 'string') throw new Error(aim);
      expect(inWords(aim)).toBe(text);
    }
    // Exact, and not cut off like the size of a file: a limit must not say less than it is.
    expect(inWords(size(1_234_567))).toBe('1.234567 MB');
  });
});

describe('the slider', () => {
  it('has a place for every limit, and any size at the end', () => {
    expect(aimAt(LAST)).toEqual(ANY);
    expect(stepOf(ANY)).toBe(LAST);
    expect(stepOf({ bytes: null, width: 1080 })).toBe(LAST);
    for (let step = 0; step <= LAST; step += 1) expect(stepOf(aimAt(step))).toBe(step);
    // Between two places it stands at the lower one.
    expect(aimAt(stepOf(size(11_000_000)))).toEqual(size(10_000_000));
    expect(stepOf(size(10_000))).toBe(0);
  });

  it('knows equal limits', () => {
    expect(same(size(5), { ...size(5) })).toBe(true);
    expect(same(size(5), ANY)).toBe(false);
  });
});

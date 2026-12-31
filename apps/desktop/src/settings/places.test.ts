import { describe, expect, it } from 'vitest';
import { LIMITS } from '../core/stand-in-papers';
import { blank, limitsOf, rowsOf } from './places';

const row = (name: string, text: string) => ({ ...blank(), name, text });

describe('the limits in the settings', () => {
  it('are written as people write them, and read back the same', () => {
    const rows = rowsOf(LIMITS);
    expect(rows[0]).toMatchObject({ name: 'University portal', text: '10 MB' });
    expect(rows[2]).toMatchObject({ name: 'Instagram', text: '1080 px' });
    expect(limitsOf(rows)).toEqual({ limits: LIMITS });
  });

  it('can have both, and a number alone counts MB', () => {
    const rows = [row(' Forum ', '2 mb, 1200 px'), row('Portal', '15')];
    expect(limitsOf(rows)).toEqual({
      limits: [
        { name: 'Forum', bytes: 2_000_000, width: 1200 },
        { name: 'Portal', bytes: 15_000_000, width: null },
      ],
    });
  });

  it('leave out a row that is still empty', () => {
    expect(limitsOf([row('Forum', '2 MB'), blank()])).toMatchObject({
      limits: [{ name: 'Forum' }],
    });
    expect(limitsOf([blank()])).toEqual({ limits: [] });
  });

  it('say what is wrong, and in which row', () => {
    const wrong = (...rows: [string, string][]) => {
      const all = rows.map(([name, text]) => row(name, text));
      const read = limitsOf(all);
      if ('limits' in read) return 'nothing';
      return [all.findIndex(({ key }) => key === read.key), read.reason];
    };
    expect(wrong(['', '2 MB'])).toEqual([0, 'This limit needs a name.']);
    expect(wrong(['A', '2 MB'], ['a ', '3 MB'])).toEqual([1, 'There is a limit with this name.']);
    expect(wrong(['A', '2 MB'], ['B', ''])).toEqual([1, 'B needs a size or a width.']);
    expect(wrong(['A', 'any size'])).toEqual([0, 'A needs a size or a width.']);
    expect(wrong(['A', '3 cats'])).toEqual([
      0,
      'Write a size, such as 10 MB, or a width, such as 1080 px.',
    ]);
    expect(wrong(['A', '1 kb'])).toEqual([0, 'No file is that small. 10 KB is the least.']);
  });
});

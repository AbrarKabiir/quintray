import { describe, expect, it } from 'vitest';
import { EMPTY_POST, onDial, type PostState, weigh } from './post';

const MB = 1e6;
const post = (over: Partial<PostState>) => weigh({ ...EMPTY_POST, ...over });
const ten = { bytes: 10 * MB, width: null };

describe('the scale in the post room', () => {
  it('shows no number while there is no parcel, because the scene shows only real files', () => {
    expect(post({})).toMatchObject({ number: '', unit: '', mark: null, stamped: false });
  });

  it('shows the limit, and the parcel is as large as that', () => {
    expect(post({ limit: ten })).toMatchObject({ number: '10', unit: 'MB' });
    const sizes = [0.5, 10, 64, 2000].map((mb) => post({ limit: { ...ten, bytes: mb * MB } }).size);
    expect(sizes).toEqual(sizes.toSorted((a, b) => a - b));
    expect(new Set(sizes).size).toBe(4);
    expect(post({ limit: { bytes: null, width: 1080 } })).toMatchObject({
      number: '1080',
      unit: 'px',
    });
  });

  it('shows what the file weighs once that is known, and keeps the mark of the limit', () => {
    const before = post({ limit: ten });
    const fits = post({ limit: ten, weight: 9.6 * MB, fits: true });
    expect(fits).toMatchObject({ number: '9.6', unit: 'MB', stamped: true, mark: before.mark });
    expect(fits.needle).toBeLessThan(fits.mark ?? 0);
    const heavy = post({ limit: ten, weight: 12.4 * MB });
    expect(heavy.needle).toBeGreaterThan(heavy.mark ?? 1);
    expect(heavy.stamped).toBe(false);
  });

  it('without a limit it shows the file as it is', () => {
    expect(post({ limit: { bytes: null, width: null }, weight: 4.6 * MB })).toMatchObject({
      ...{ number: '4.6', unit: 'MB', mark: null },
    });
  });

  it('never leaves the dial, and never outgrows the scale', () => {
    for (const bytes of [1, 1e5, 1e9, 1e12]) {
      expect(onDial(bytes)).toBeGreaterThanOrEqual(0);
      expect(onDial(bytes)).toBeLessThanOrEqual(1);
      expect(post({ limit: ten, weight: bytes }).size).toBeLessThanOrEqual(0.48);
    }
  });
});

import { describe, expect, it } from 'vitest';
import type { FoundFile, JobState } from '../core/core';
import { EMPTY_POST } from '../scene/post';
import { type Aim, ANY } from './aim';
import { onScale } from './onScale';
import type { Parcel, ParcelJob } from './share';

const TEN: Aim = { bytes: 10_000_000, width: null };
const file = { path: 'a.jpg', name: 'a.jpg', bytes: 24_000_000 } as FoundFile;
const parcel: Parcel = { key: 1, is: 'photo', file };
const job = (state: JobState, aim = TEN): ParcelJob => ({
  ...{ key: 1, job: 1, state, stopping: false, of: parcel, aim },
  ...{ place: null, clean: true, orSmallest: false },
});
const done = (bytes: number): JobState => ({
  ...{ is: 'done', path: 'a (small).jpg', proof: 'Checked.', notes: [], bytes },
});
const failed: JobState = { is: 'failed', reason: '', next: 'smallest', log: '', smallest: 12e6 };
const scale = (jobs: ParcelJob[], aim = TEN, packing = null) =>
  onScale({ parcels: [parcel], jobs, aim }, packing);

describe('what the scale weighs', () => {
  it('is nothing before there is a file', () => {
    expect(onScale({ parcels: [], jobs: [], aim: TEN }, null)).toEqual(EMPTY_POST);
  });

  it('is the limit while somebody chooses, and stays so during the work', () => {
    const chosen = { limit: TEN, weight: null, fits: false };
    expect(scale([])).toEqual(chosen);
    expect(scale([job({ is: 'running', share: 0.4 })])).toEqual(chosen);
  });

  it('is the file itself when every size is fine', () => {
    expect(scale([], ANY)).toEqual({ limit: ANY, weight: 24_000_000, fits: false });
  });

  it('is the new file, and only what is small enough gets its tick', () => {
    expect(scale([job(done(9.6e6))])).toEqual({ limit: TEN, weight: 9.6e6, fits: true });
    expect(scale([job(failed)])).toEqual({ limit: TEN, weight: 12e6, fits: false });
    // Of several, the heaviest. One that failed takes the tick away.
    expect(scale([job(done(2e6)), job(done(9e6))])).toMatchObject({ weight: 9e6, fits: true });
    expect(scale([job(done(2e6)), job(failed)])).toMatchObject({ weight: 12e6, fits: false });
  });

  it('has a tick for a file that was small enough already', () => {
    const fine: JobState = { is: 'failed', reason: '', next: 'none', log: '', fine: true };
    expect(scale([job(fine)])).toMatchObject({ weight: 24_000_000, fits: true });
  });

  it('is the assignment, when one is packed', () => {
    const pack = {
      ...{ root: 'Lab3', seen: null, putBack: [], most: 10e6 },
      named: { name: 'x', problem: null },
    };
    expect(onScale({ parcels: [], jobs: [], aim: TEN }, { ...pack, job: null })).toEqual({
      ...{ limit: TEN, weight: null, fits: false },
    });
    const packed = { ...pack, root: 'Lab3', name: 'x', key: 1, job: 1, stopping: false };
    const packing = { ...pack, job: { ...packed, state: done(2.1e6) } };
    expect(onScale({ parcels: [], jobs: [], aim: TEN }, packing)).toMatchObject({
      ...{ weight: 2.1e6, fits: true },
    });
  });
});

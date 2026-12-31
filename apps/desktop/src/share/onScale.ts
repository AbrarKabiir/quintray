import { useMemo } from 'react';
import { passed } from '../jobs';
import { EMPTY_POST, type PostState } from '../scene/post';
import type { Packing } from './pack';
import { type Desk, type ParcelJob, phase, ready } from './share';

type Room = Pick<Desk, 'parcels' | 'aim'> & { jobs: readonly ParcelJob[] };

const heaviest = (all: readonly (number | undefined)[]): number | null => {
  const known = all.filter((bytes) => bytes !== undefined);
  return known.length > 0 ? Math.max(...known) : null;
};

/** What a file weighs now, or the least that it could weigh. */
function weightOf(job: ParcelJob): number | undefined {
  const { state, of } = job;
  if (state.is === 'done') return state.bytes;
  if (state.is !== 'failed') return undefined;
  return state.fine ? of.file.bytes : state.smallest;
}

/**
 * The post room in the house, from the person's real files. It changes when they choose and when
 * all of the work is over, so the house does not disturb it.
 */
export function onScale({ parcels, jobs, aim }: Room, packing: Packing | null): PostState {
  if (packing) {
    const { job, most } = packing;
    const isDone = job !== null && passed(job);
    return {
      limit: { bytes: most, width: null },
      weight: isDone && job.state.is === 'done' ? (job.state.bytes ?? null) : null,
      fits: isDone,
    };
  }
  const now = phase(parcels, jobs);
  if (now === 'empty') return EMPTY_POST;
  if (now === 'done') {
    return {
      ...{ limit: jobs[0]?.aim ?? aim, weight: heaviest(jobs.map(weightOf)) },
      fits: jobs.every(ready),
    };
  }
  const isAny = aim.bytes === null && aim.width === null;
  const weight = isAny ? heaviest(parcels.map(({ file }) => file.bytes)) : null;
  return { limit: aim, weight, fits: false };
}

/** The same object as long as nothing on the scale is different, so that the house is not drawn. */
export function useScale(room: Room, packing: Packing | null) {
  const key = JSON.stringify(onScale(room, packing));
  return useMemo(() => JSON.parse(key) as PostState, [key]);
}

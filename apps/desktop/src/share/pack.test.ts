import { describe, expect, it } from 'vitest';
import type { JobState, PackSeen } from '../core/core';
import {
  asks,
  beginPack,
  headline,
  jobText,
  mainAction,
  notYet,
  type Packing,
  packWish,
  sketch,
  story,
  whyOut,
} from './pack';

const seen = (over: Partial<Extract<PackSeen, { is: 'seen' }>> = {}): PackSeen => ({
  ...{ is: 'seen', count: 12, bytes: 3_400_000, files: [], leftOut: [] },
  ...over,
});
const packing = (over: Partial<Packing> = {}): Packing => ({
  ...{ root: 'D:\\CSE321\\Lab3', seen: seen(), putBack: [], most: 10_000_000 },
  ...{ named: { name: '2211043_CSE321_Lab3', problem: null }, job: null },
  ...over,
});
const inState = (state: JobState) =>
  packing({ job: { ...beginPack(packing(), '2211043_CSE321_Lab3'), state } });

describe('the name of an assignment', () => {
  it('asks only for what the pattern needs, in its order', () => {
    expect(asks('{id}_{course}_{task}')).toEqual(['id', 'course', 'task']);
    expect(asks('{task} by {name}, {date}, {name}')).toEqual(['task', 'name']);
    expect(asks('homework')).toEqual([]);
    expect(asks('{shoe size}')).toEqual([]);
  });

  it('is shown before it is complete, with the words that are missing', () => {
    const words = { id: '2211043', course: ' ', task: '', name: '', date: '2026-12-31' };
    expect(sketch('{id}_{course}_{task}', words)).toBe('2211043_course_task');
    expect(sketch('{date} {name}', words)).toBe('2026-12-31 name');
  });
});

describe('the words', () => {
  it('say what will be packed', () => {
    expect(headline(packing())).toBe('Pack your assignment');
    expect(story(packing(), 'the snow', null)).toBe('From the folder Lab3. It stays as it is.');
    expect(mainAction(packing())).toBe('Pack 12 files');
    expect(mainAction(packing({ seen: seen({ count: 1 }) }))).toBe('Pack 1 file');
    expect(mainAction(packing({ seen: null }))).toBe('Pack it');
  });

  it('say what is missing', () => {
    expect(notYet(packing())).toBe('');
    expect(notYet(packing({ seen: null }))).toBe('Looking through the folder.');
    const problem = 'The name still needs your id.';
    expect(notYet(packing({ named: { name: null, problem } }))).toBe(problem);
    expect(notYet(packing({ seen: seen({ count: 0 }) }))).toBe('Nothing is left to pack.');
    const refused: PackSeen = { is: 'refused', reason: 'This folder is not there any more.' };
    expect(notYet(packing({ seen: refused }))).toBe('This folder is not there any more.');
  });

  it('say why something stays at home, and how much it is', () => {
    const out = { path: '.env', files: 1, bytes: 80, why: 'It has passwords.', mayReturn: true };
    expect(whyOut(out)).toBe('It has passwords.');
    expect(whyOut({ ...out, files: 1204, bytes: 82_000_000, why: 'Made again.' })).toBe(
      'Made again. 1,204 files, 82 MB.',
    );
  });

  it('tell how it went', () => {
    const done: JobState = {
      ...{ is: 'done', path: 'D:\\CSE321\\2211043_CSE321_Lab3.zip', bytes: 2_100_000 },
      ...{ proof: 'Checked. 12 files, 2.1 MB.', notes: ['3 things were left out.'] },
    };
    expect(headline(inState({ is: 'running', share: 0 }))).toBe('Packing your assignment');
    expect(headline(inState(done))).toBe('Ready to hand in');
    expect(story(inState(done), 'the snow', null)).toBe('Saved next to the folder.');
    expect(story(inState(done), 'the snow', 'D:\\CSE321')).toBe('Saved in CSE321.');
    const failed: JobState = { is: 'failed', reason: 'Too large.', next: 'none', log: '' };
    expect(headline(inState(failed))).toBe('Your assignment is not packed');
    expect(headline(inState({ is: 'cancelled' }))).toBe('Stopped');
    const { job } = inState(failed);
    expect(job && jobText(job)).toBe('Not packed. Too large. Your folder is safe.');
    const checking = inState({ is: 'checking' }).job;
    expect(checking && jobText(checking)).toBe('Unpacking it once, to compare every file');
  });
});

it('the wish has the folder, the name, the limit and what comes along', () => {
  const job = beginPack(packing({ putBack: ['bin\\tool.exe'] }), 'Lab3');
  expect(packWish(job, null)).toEqual([
    {
      job: job.job,
      paths: ['D:\\CSE321\\Lab3'],
      work: { does: 'pack', name: 'Lab3', putBack: ['bin\\tool.exe'], most: 10_000_000 },
      folder: null,
    },
  ]);
});

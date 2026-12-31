import { describe, expect, it } from 'vitest';
import type { FoundFile, JobState } from '../core/core';
import { formatOfName } from '../core/formats';
import { type Aim, ANY } from './aim';
import {
  add,
  aloud,
  begin,
  type Desk,
  headline,
  jobText,
  mainAction,
  needs,
  nextButton,
  notYet,
  type Parcel,
  type ParcelJob,
  parcelText,
  ready,
  smallestOf,
  story,
  weight,
  wishes,
} from './share';

const MB = 1_000_000;
const file = (name: string, bytes = 48.2 * MB): FoundFile => ({
  ...{ path: `C:\\Sam\\${name}`, name, bytes, format: formatOfName(name), trouble: null },
  paper: name.endsWith('.pdf') ? 'pdf' : name.endsWith('.docx') ? 'word' : null,
});
const parcels = (...files: FoundFile[]) => add([], files).parcels;
const at = (bytes: number | null, width: number | null = null): Aim => ({ bytes, width });
const desk = (over: Partial<Desk> = {}): Desk => ({
  ...{ parcels: parcels(file('report.pdf')), aim: at(10 * MB), place: 'Portal', clean: true },
  ...over,
});
const one = (over: Partial<Desk> = {}): ParcelJob => {
  const [job] = begin(desk(over));
  if (!job) throw new Error('no job');
  return job;
};
const inState = (job: ParcelJob, state: JobState): ParcelJob => ({ ...job, state });
const DONE: JobState = {
  ...{ is: 'done', path: 'C:\\Sam\\report small.pdf', bytes: 9.8 * MB, notes: [] },
  proof: '9.8 MB instead of 48.2 MB.',
};
const TOO_LARGE: JobState = {
  ...{ is: 'failed', next: 'smallest', smallest: 12.4 * MB, log: '' },
  reason: 'It cannot get that small. The smallest Quintray can make is 12.4 MB.',
};
const FINE: JobState = {
  ...{ is: 'failed', next: 'none', fine: true, log: '' },
  reason: 'This fits already. Send it as it is.',
};
const BROKEN: JobState = {
  ...{ is: 'failed', next: 'other-copy', log: '', reason: 'This file is damaged or cut off.' },
};

describe('what comes into the post room', () => {
  it('is photos, videos and PDFs, each once', () => {
    const files = ['a.jpg', 'b.mp4', 'c.pdf', 'a.jpg', 'd.docx', 'e.mp3', 'f.gif'].map((name) =>
      file(name),
    );
    const { parcels, refused } = add([], files);
    expect(parcels.map(({ is }) => is)).toEqual(['photo', 'video', 'pdf']);
    expect(refused.map(({ name }) => name)).toEqual(['d.docx', 'e.mp3', 'f.gif']);
  });
});

describe('what has to be done', () => {
  const [pdf] = parcels(file('a.pdf', 5 * MB)) as [Parcel];
  const [photo] = parcels(file('a.jpg', 5 * MB)) as [Parcel];

  it('is nothing for a file that fits already', () => {
    expect(needs(pdf, desk())).toBe(false);
    expect(needs(pdf, desk({ aim: at(4 * MB) }))).toBe(true);
    expect(needs(pdf, desk({ aim: at(5 * MB) }))).toBe(false);
    expect(needs(photo, desk({ clean: false }))).toBe(false);
  });

  it('includes taking the place out, but a PDF has none', () => {
    expect(needs(photo, desk())).toBe(true);
    expect(needs(photo, desk({ aim: ANY }))).toBe(true);
    expect(needs(pdf, desk({ aim: ANY }))).toBe(false);
  });

  it('leaves the width to the core, which can look at the picture', () => {
    expect(needs(photo, desk({ aim: at(null, 1080), clean: false }))).toBe(true);
    expect(needs(pdf, desk({ aim: at(null, 1080) }))).toBe(false);
  });
});

describe('the work', () => {
  it('is sent with the limit, its name and the choice', () => {
    const jobs = begin(desk({ parcels: parcels(file('a.jpg'), file('b.pdf')) }));
    expect(wishes(jobs, null)).toEqual([
      {
        job: jobs[0]?.job,
        paths: ['C:\\Sam\\a.jpg'],
        work: {
          does: 'fit',
          limit: { name: 'Portal', bytes: 10 * MB, width: null },
          clean: true,
          orSmallest: false,
        },
        folder: null,
      },
      {
        job: jobs[1]?.job,
        paths: ['C:\\Sam\\b.pdf'],
        // The core refuses to clean a PDF, so it is not asked to.
        work: expect.objectContaining({ does: 'fit', clean: false }),
        folder: null,
      },
    ]);
    const [any] = wishes(begin(desk({ parcels: parcels(file('a.jpg')), aim: ANY })), 'D:\\New');
    expect(any).toMatchObject({ work: { limit: null, clean: true }, folder: 'D:\\New' });
  });

  it('skips a file that fits, and says so', () => {
    const jobs = begin(desk({ parcels: parcels(file('a.pdf', MB), file('b.pdf')) }));
    expect(jobs.map(({ state }) => state.is)).toEqual(['failed', 'queued']);
    expect(wishes(jobs, null)).toHaveLength(1);
    expect(jobs.map(ready)).toEqual([true, false]);
    expect(jobText(jobs[0] as ParcelJob)).toBe('It fits already. Send it as it is.');
  });

  it('gives a video that only has to lose its place a width when there is one', () => {
    const both = desk({ parcels: parcels(file('a.mp4', MB)), aim: at(10 * MB, 1280) });
    expect(wishes(begin(both), null)).toMatchObject([{ work: { limit: { width: 1280 } } }]);
  });
});

describe('the words', () => {
  it('say what is there and what will happen', () => {
    expect(headline([], [], ANY)).toBe('Bring something to send');
    expect(headline(parcels(file('a.pdf')), [], at(MB))).toBe('Make your PDF fit');
    const two = parcels(file('a.jpg'), file('b.jpg'));
    expect(headline(two, [], at(MB))).toBe('Make your 2 photos fit');
    expect(headline([...two, ...parcels(file('c.mp4'))], [], at(MB))).toBe('Make your 3 files fit');
    expect(headline(two, [], ANY)).toBe('Get your 2 photos ready');
    expect(story(desk(), [], 'the snow', null)).toBe('Where is it going?');
    expect(story(desk({ parcels: two }), [], 'the snow', null)).toBe(
      'Where are they going? Each one may be that large.',
    );
  });

  it('are on the main button', () => {
    expect(mainAction(desk())).toBe('Make it fit');
    expect(mainAction(desk({ parcels: parcels(file('a.pdf'), file('b.pdf')) }))).toBe(
      'Make both fit',
    );
    const three = parcels(file('a.pdf'), file('b.pdf'), file('c.pdf', MB));
    expect(mainAction(desk({ parcels: three }))).toBe('Make 2 of 3 fit');
    const small = parcels(file('a.jpg', MB));
    expect(mainAction(desk({ parcels: small }))).toBe('Take the place out');
    expect(mainAction(desk({ parcels: parcels(file('a.jpg', MB), file('b.jpg', MB)) }))).toBe(
      'Take the place out of both',
    );
  });

  it('say when there is nothing to do', () => {
    expect(notYet(desk())).toBe('');
    expect(notYet(desk({ parcels: parcels(file('a.pdf', MB)) }))).toBe(
      'It fits already. Send it as it is.',
    );
    const two = parcels(file('a.pdf', MB), file('b.pdf', MB));
    expect(notYet(desk({ parcels: two }))).toBe('They all fit already. Send them as they are.');
    expect(notYet(desk({ aim: ANY }))).toBe('Choose a limit first.');
    expect(notYet(desk({ aim: at(null, 1080) }))).toBe(
      'This limit is a width, and a PDF has none. Choose a size.',
    );
  });

  it('are short beside each file', () => {
    const [pdf] = parcels(file('a.pdf')) as [Parcel];
    const [little] = parcels(file('a.pdf', MB)) as [Parcel];
    expect(parcelText(pdf, desk())).toBe('48.2 MB');
    expect(parcelText(little, desk())).toBe('1 MB, fits already');
    const [odd] = parcels({ ...file('a.png', MB), format: 'jpg' }) as [Parcel];
    expect(parcelText(odd, desk())).toBe('1 MB, fits already');
  });

  it('tell how it went', () => {
    const job = one();
    const told = (state: JobState) => headline([], [inState(job, state)], job.aim);
    expect(told({ is: 'running', share: 0.4 })).toBe('Making it fit');
    expect(told(DONE)).toBe('Ready to send');
    expect(told(FINE)).toBe('Ready to send');
    expect(told(TOO_LARGE)).toBe('It cannot get that small');
    expect(told(BROKEN)).toBe('Your file is not ready');
    expect(told({ is: 'cancelled' })).toBe('Stopped');
    const three = [DONE, FINE, TOO_LARGE].map((state) => inState(one(), state));
    expect(headline([], three, job.aim)).toBe('2 of 3 are ready');
    const all = [DONE, FINE].map((state) => inState(one(), state));
    expect(headline([], all, job.aim)).toBe('Both files are ready');
  });

  it('tell where it is, or that nothing was saved', () => {
    const job = one();
    const told = (state: JobState, folder: string | null = null) =>
      story(desk(), [inState(job, state)], 'the snow', folder);
    expect(told(DONE)).toBe('Saved next to the original.');
    expect(told(DONE, 'D:\\Sent')).toBe('Saved in Sam.');
    expect(told(FINE)).toBe('Nothing had to be changed.');
    expect(told(TOO_LARGE)).toBe('The limit is 10 MB. This is the smallest Quintray can make:');
    expect(told(BROKEN)).toBe('Nothing was saved. Your original is safe.');
  });

  it('say the size in large letters, once it is measured', () => {
    const job = one();
    expect(weight([inState(job, DONE)])).toBe('9.8 MB');
    expect(weight([inState(job, FINE)])).toBe('48.2 MB');
    expect(weight([inState(job, TOO_LARGE)])).toBe('12.4 MB');
    expect(weight([inState(job, BROKEN)])).toBe('');
    expect(weight([inState(job, { is: 'running', share: 0.5 })])).toBe('');
    expect(weight([inState(job, DONE), inState(one(), DONE)])).toBe('');
  });

  it('are read aloud when one of several ends', () => {
    const [a, b] = [one(), one()];
    const after = [inState(a, DONE), b];
    expect(aloud([a, b], after)).toBe('report small.pdf is ready.');
    expect(aloud(after, [inState(a, DONE), inState(b, DONE)])).toBe('');
  });
});

describe('what helps afterwards', () => {
  it('is the smallest size, with its number', () => {
    const job = inState(one(), TOO_LARGE);
    expect(nextButton(job)).toEqual({ label: 'Save it with 12.4 MB', does: 'smallest' });
    const [again] = wishes([{ ...smallestOf(job), job: 9 }], null);
    expect(again).toMatchObject({ job: 9, work: { orSmallest: true } });
  });

  it('is another try, a folder or the engine', () => {
    const does = (next: 'again' | 'other-folder' | 'engine' | 'none') =>
      nextButton(inState(one(), { is: 'failed', reason: '', log: '', next }))?.does;
    expect(does('again')).toBe('again');
    expect(does('other-folder')).toBe('folder');
    expect(does('engine')).toBe('engine');
    expect(does('none')).toBeUndefined();
    expect(nextButton(inState(one(), FINE))).toBeNull();
    expect(nextButton(inState(one(), { is: 'cancelled' }))?.does).toBe('again');
  });
});

import { describe, expect, it } from 'vitest';
import type { FoundFile, Glance, JobState, OfficeFound, Paper } from '../core/core';
import { again } from '../jobs';
import { allPages, isChanged } from './pages';
import {
  add,
  aloud,
  begin,
  type Desk,
  glanced,
  headline,
  jobName,
  jobText,
  lacks,
  mainAction,
  move,
  moveTo,
  mustAsk,
  nextButton,
  notYet,
  offers,
  type PaperJob,
  ranges,
  type Sheet,
  sheetText,
  story,
  USUAL,
  type Wanted,
  wishes,
} from './papers';

const PAPERS: Record<string, Paper> = {
  pdf: 'pdf',
  docx: 'word',
  xlsx: 'excel',
  pptx: 'powerpoint',
};
const file = (name: string): FoundFile => ({
  path: `C:\\Papers\\${name}`,
  name,
  bytes: 2_400_000,
  format: name.endsWith('.jpg') ? 'jpg' : null,
  paper: PAPERS[name.split('.')[1] ?? ''] ?? null,
  trouble: null,
});
type Opens = Extract<Glance, { is: 'opens' }>;
const opens = (over: Partial<Opens> = {}): Opens => ({
  is: 'opens',
  pages: 12,
  scan: false,
  signed: false,
  mayChange: true,
  mayCopy: true,
  ...over,
});
/** Papers on the desk, already looked into. */
const sheets = (...names: string[]): Sheet[] =>
  add([], names.map(file)).sheets.map((sheet) =>
    sheet.is === 'pdf' ? { ...sheet, about: opens() } : sheet,
  );
const desk = (wanted: Wanted, those: Sheet[], over: Partial<Desk> = {}): Desk => ({
  ...{ sheets: those, wanted, choices: USUAL, places: allPages(12) },
  ...over,
});
const all: OfficeFound = { word: true, excel: true, powerpoint: true, libre: false };
const none: OfficeFound = { word: false, excel: false, powerpoint: false, libre: false };
const libre: OfficeFound = { ...none, libre: true };

const failed = (next: Extract<JobState, { is: 'failed' }>['next']): JobState => ({
  ...{ is: 'failed', reason: 'This PDF is a scan.', next, log: '' },
});
const done = (path: string): JobState => ({
  ...{ is: 'done', path, proof: '12 pages, each like its original.', notes: ['Read it once.'] },
});
const jobs = (wanted: Wanted, ...names: string[]) => begin(desk(wanted, sheets(...names)), true);
const inState = (job: PaperJob | undefined, state: JobState): PaperJob => {
  if (!job) throw new Error('no job');
  return { ...job, state };
};

describe('papers on the desk', () => {
  it('lie there once, in the order they came', () => {
    const { sheets, refused } = add([], ['b.pdf', 'a.jpg', 'b.pdf', 'c.docx'].map(file));
    expect(sheets.map(({ file, is }) => [file.name, is])).toEqual([
      ['b.pdf', 'pdf'],
      ['a.jpg', 'photo'],
      ['c.docx', 'word'],
    ]);
    expect(refused).toEqual([]);
  });

  it('can be moved, but not over the ends', () => {
    const three = sheets('a.pdf', 'b.pdf', 'c.pdf');
    const names = (list: Sheet[]) => list.map(({ file }) => file.name[0]).join('');
    const [a, , c] = three as [Sheet, Sheet, Sheet];
    expect(names(move(three, a.key, 1))).toBe('bac');
    expect(names(move(three, a.key, -1))).toBe('abc');
    expect(names(move(three, c.key, 1))).toBe('abc');
    expect(names(moveTo(three, 2, 0))).toBe('cab');
    expect(names(moveTo(three, 0, 3))).toBe('bca');
    expect(names(moveTo(three, 1, 1))).toBe('abc');
    expect(names(moveTo(three, 1, 2))).toBe('abc');
  });

  it('are put aside when they do not open, with the reason', () => {
    const [a] = sheets('a.pdf') as [Sheet];
    const next = glanced([a], a.key, { is: 'refused', reason: 'This PDF needs a password.' });
    expect(next).toEqual({
      sheets: [],
      refused: 'Left out: a.pdf. This PDF needs a password.',
    });
    // Somebody removed it before the answer came.
    expect(glanced([], a.key, opens())).toEqual({ sheets: [], refused: '' });
  });
});

describe('what is offered', () => {
  it('is only what fits', () => {
    expect(offers(sheets('a.pdf'), all)[0]).toBe('to-word');
    expect(offers(sheets('a.pdf'), all)).not.toContain('join');
    expect(offers(sheets('a.pdf', 'b.pdf'), all)[0]).toBe('join');
    // Pages of two PDFs at once would be a riddle.
    expect(offers(sheets('a.pdf', 'b.pdf'), all)).not.toContain('pages');
    expect(offers(sheets('a.jpg', 'b.jpg'), all)).toEqual(['album', 'read']);
    expect(offers(sheets('a.docx'), all)).toEqual(['to-pdf']);
    expect(offers([], all)).toEqual([]);
  });

  it('starts with reading for a scan', () => {
    const scan = sheets('a.pdf').map((sheet) => ({ ...sheet, about: opens({ scan: true }) }));
    expect(offers(scan, all)[0]).toBe('read');
  });

  it('has Word last when Word is not here, and says what is missing', () => {
    expect(offers(sheets('a.pdf'), none).at(-1)).toBe('to-word');
    expect(lacks('to-word', sheets('a.pdf'), libre)).toContain('needs Microsoft Word');
    expect(lacks('to-word', sheets('a.pdf'), all)).toBe('');
    expect(lacks('to-pdf', sheets('a.docx', 'b.xlsx'), none)).toBe(
      'This needs Microsoft Word and Excel or LibreOffice, and they are not on this PC.',
    );
    expect(lacks('to-pdf', sheets('a.docx'), libre)).toBe('');
    // Nobody has looked yet, so nothing is claimed.
    expect(lacks('to-word', sheets('a.pdf'), null)).toBe('');
  });
});

describe('the question about Microsoft Office', () => {
  it('names the programs that would be used, and comes only once', () => {
    expect(mustAsk('to-word', sheets('a.pdf'), all, null)).toBe('Word');
    expect(mustAsk('to-pdf', sheets('a.docx', 'b.xlsx', 'c.pptx'), all, null)).toBe(
      'Word, Excel and PowerPoint',
    );
    expect(mustAsk('to-word', sheets('a.pdf'), all, true)).toBe('');
    expect(mustAsk('join', sheets('a.pdf', 'b.pdf'), all, null)).toBe('');
    expect(mustAsk('to-pdf', sheets('a.docx'), libre, null)).toBe('');
  });

  it('is not asked again after a no when LibreOffice can do it', () => {
    const both = { ...all, libre: true };
    expect(mustAsk('to-pdf', sheets('a.docx'), both, false)).toBe('');
    expect(mustAsk('to-pdf', sheets('a.docx'), both, null)).toBe('Word');
    expect(mustAsk('to-word', sheets('a.pdf'), both, false)).toBe('Word');
  });
});

describe('cutting at pages', () => {
  it('understands how people write it', () => {
    expect(ranges('1-3, 4 – 12;5', 12)).toEqual([
      [0, 2],
      [3, 11],
      [4, 4],
    ]);
  });

  it('says what is wrong', () => {
    expect(ranges('', 12)).toContain('such as 1-3');
    expect(ranges('1-3, all', 12)).toBe('"all" is not a page or a range such as 1-3.');
    expect(ranges('0-3', 12)).toBe('This PDF has the pages 1 to 12.');
    expect(ranges('4-13', 12)).toBe('This PDF has the pages 1 to 12.');
    expect(ranges('5-3', 12)).toBe('"5-3" goes backwards.');
    expect(ranges('99999999999', 12)).toContain('is not a page');
  });
});

describe('the main button', () => {
  it('names what will happen', () => {
    const label = (wanted: Wanted, ...names: string[]) =>
      mainAction(desk(wanted, sheets(...names)));
    expect(label('to-word', 'a.pdf')).toBe('Turn it into Word');
    expect(label('join', 'a.pdf', 'b.pdf')).toBe('Join into one PDF, 24 pages');
    expect(label('split', 'a.pdf')).toBe('Make 12 PDFs');
    expect(label('pictures', 'a.pdf')).toBe('Make 12 pictures');
    expect(label('album', 'a.jpg')).toBe('Make one PDF, 1 page');
    // Only what the work takes is counted.
    expect(label('join', 'a.pdf', 'b.pdf', 'c.docx')).toBe('Join into one PDF, 24 pages');
    expect(mainAction(desk('join', add([], [file('a.pdf')]).sheets))).toBe('Join into one PDF');
  });

  it('says why it waits', () => {
    const one = sheets('a.pdf');
    expect(notYet(desk('pages', one))).toBe('Move, turn or leave out a page first.');
    const out = allPages(12).map((place) => ({ ...place, out: true }));
    expect(notYet(desk('pages', one, { places: out }))).toBe('Keep at least one page.');
    expect(notYet(desk('read', one, { choices: { ...USUAL, languages: [] } }))).toContain(
      'at least one language',
    );
    const long = { ...USUAL, every: 12 };
    expect(notYet(desk('split', one, { choices: long }))).toBe(
      'It has only 12 pages, so there is nothing to cut.',
    );
    expect(notYet(desk('split', one, { choices: { ...USUAL, cut: 'at', at: '3-2' } }))).toBe(
      '"3-2" goes backwards.',
    );
    expect(notYet(desk('split', one))).toBe('');
    expect(notYet(desk('to-word', one))).toBe('');
  });
});

describe('the work', () => {
  it('is one job for all, or one for each', () => {
    expect(jobs('join', 'a.pdf', 'b.pdf')).toHaveLength(1);
    expect(jobs('read', 'a.pdf', 'b.jpg')).toHaveLength(1);
    expect(jobs('shrink', 'a.pdf', 'b.pdf')).toHaveLength(2);
    // The Word file stays out of it.
    const [join] = wishes(jobs('join', 'b.pdf', 'x.docx', 'a.pdf'), 'D:\\Out');
    expect(join).toMatchObject({
      paths: ['C:\\Papers\\b.pdf', 'C:\\Papers\\a.pdf'],
      work: { does: 'join' },
      folder: 'D:\\Out',
    });
  });

  it('takes only the pages that stay', () => {
    const places = allPages(3).toReversed();
    const [, second] = places;
    if (second) Object.assign(second, { out: true });
    expect(isChanged(allPages(3))).toBe(false);
    expect(isChanged(places)).toBe(true);
    const [job] = begin(desk('pages', sheets('a.pdf'), { places }), false);
    expect(job?.work).toEqual({
      does: 'arrange',
      leaves: [
        { page: 2, turn: 0 },
        { page: 0, turn: 0 },
      ],
    });
  });

  it('gets a new number for a second try', () => {
    const [job] = jobs('shrink', 'a.pdf');
    const { jobs: next, fresh } = again([inState(job, failed('again'))], () => true);
    expect(fresh).toEqual(next);
    expect(next[0]?.job).not.toBe(job?.job);
    expect(next[0]).toMatchObject({ key: job?.key, state: { is: 'queued' } });
  });
});

describe('what the panel says', () => {
  it('about the papers', () => {
    expect(headline([], [])).toBe('Bring your papers in');
    expect(headline(sheets('a.pdf'), [])).toBe('What does your PDF need?');
    expect(headline(sheets('a.jpg', 'b.jpg'), [])).toBe('What do your 2 photos need?');
    expect(headline(sheets('a.pdf', 'b.docx'), [])).toBe('What do your 2 files need?');
  });

  it('about the work', () => {
    const [job] = jobs('to-word', 'a.pdf');
    const one = [job as PaperJob];
    expect(headline([], one)).toBe('Making a Word file');
    const good = inState(job, done('C:\\Papers\\a.docx'));
    expect(headline([], [good])).toBe('Your Word file is ready');
    expect(story([], [good], 'the snow', null)).toBe('Saved next to the original.');
    const away = inState(job, done('D:\\Out\\a.docx'));
    expect(story([], [away], 'the snow', 'D:\\Out')).toBe('Saved in Out.');
    expect(headline([], [inState(job, { is: 'cancelled' })])).toBe('Stopped');
    expect(headline([], [inState(job, failed('read-scan'))])).toBe('Your file is not ready');
  });

  it('in a row, before the work', () => {
    const [pdf, photo] = sheets('a.pdf', 'b.jpg') as [Sheet, Sheet];
    expect(sheetText(pdf, 'join')).toBe('12 pages');
    expect(sheetText(pdf, 'to-word')).toBe('12 pages, 2.4 MB');
    expect(sheetText(photo, 'join')).toBe('Stays out of this.');
    expect(sheetText({ ...pdf, about: null }, 'join')).toBe('2.4 MB. Looking inside.');
    const signed = { ...pdf, about: opens({ signed: true }) };
    expect(sheetText(signed, 'shrink')).toBe('12 pages, 2.4 MB. Signed, but the new file is not.');
    expect(sheetText(signed, 'pictures')).toBe('12 pages, 2.4 MB');
    const guarded = { ...pdf, about: opens({ mayChange: false, mayCopy: false }) };
    expect(sheetText(guarded, 'join')).toContain('does not allow changes');
    expect(sheetText(guarded, 'to-word')).toContain('does not allow copies');
  });

  it('in a row, during and after it', () => {
    const [job] = jobs('join', 'a.pdf', 'b.pdf', 'c.pdf');
    const [word] = jobs('to-word', 'a.pdf');
    const running: JobState = { is: 'running', share: 0.439 };
    expect(jobText(inState(job, running))).toBe('43%');
    expect(jobText(inState(word, running))).toBe('Word is at work. It cannot say how far it is.');
    expect(jobText({ ...inState(word, running), stopping: true })).toBe('Stopping');
    expect(jobName(job as PaperJob)).toBe('a.pdf and 2 more');
    const ready = inState(job, done('C:\\Papers\\a and 2 more.pdf'));
    expect(jobName(ready)).toBe('a and 2 more.pdf');
    expect(jobText(ready)).toBe('12 pages, each like its original. Read it once.');
    expect(jobText(inState(job, failed('other-copy')))).toBe(
      'Not saved. This PDF is a scan. If you have another copy, try that one. Your originals are safe.',
    );
  });

  it('offers the next step after a failure', () => {
    const [job] = jobs('to-word', 'a.pdf');
    expect(nextButton(inState(job, failed('read-scan')))).toEqual({
      label: 'Read it',
      does: 'read',
    });
    expect(nextButton(inState(job, failed('ask-first')))?.does).toBe('ask');
    expect(nextButton(inState(job, failed('none')))).toBe(null);
    expect(nextButton(inState(job, done('C:\\a.docx')))).toBe(null);
  });

  it('reads aloud what ended while others go on', () => {
    const [a, b] = jobs('shrink', 'a.pdf', 'b.pdf') as [PaperJob, PaperJob];
    const ready = inState(a, done('C:\\Papers\\a small.pdf'));
    expect(aloud([a, b], [ready, b])).toBe('a small.pdf is ready.');
    expect(aloud([a, b], [ready, inState(b, done('C:\\x.pdf'))])).toBe('');
  });
});

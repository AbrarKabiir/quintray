import { describe, expect, test } from 'vitest';
import type { Answer, IndexNews, Searched, SearchedFolder } from '../core/core';
import {
  about,
  aboutPhotos,
  added,
  advice,
  below,
  heard,
  invitation,
  nothing,
  progress,
  sheet,
} from './find';

const folder = (part: Partial<SearchedFolder> = {}): SearchedFolder => ({
  ...{ id: 1, path: 'D:\\notes', photos: false, files: 1204, leftOut: 0, unread: 0, there: true },
  ...part,
});
const searched = (...folders: SearchedFolder[]): Searched => ({
  ...{ folders, dayFirst: null, dayOrMonth: 0, languages: ['eng'] },
});
const answer = (part: Partial<Answer> = {}): Answer => ({
  ...{ hits: [], more: false, instead: null, alone: [] },
  ...part,
});
const hit = { path: 'D:\\a.txt', name: 'a.txt', places: [] };
const rest: IndexNews = { is: 'rest' };
const working: IndexNews = { is: 'working', done: 119, total: 1000, now: 'a.pdf', photos: false };

test('the first line counts what can be found', () => {
  expect(invitation(searched(folder(), folder({ files: 1 })), rest)).toMatch(/^1,205 files can/);
  expect(invitation(searched(folder({ files: 1 })), rest)).toMatch(/^1 file can/);
  expect(invitation(searched(folder({ files: 0 })), working)).toMatch(/You can search while/);
  expect(invitation(searched(folder({ files: 0 })), rest)).toMatch(/^Nothing that can be/);
});

test('the index says what it does, and why it waits', () => {
  expect(progress(rest)).toBeNull();
  expect(progress(working)).toEqual({ title: 'Reading file 120 of 1,000', about: 'a.pdf' });
  // The last one is done, and the next news has not come yet.
  expect(progress({ ...working, done: 1000 })?.title).toBe('Reading file 1,000 of 1,000');
  expect(progress({ ...working, photos: true })?.title).toMatch(/^Looking at photo/);
  expect(progress({ is: 'waiting', why: 'battery' })?.title).toBe('Waiting for the plug');
  expect(progress({ is: 'failed', reason: 'The drive is full.' })?.about).toBe(
    'The drive is full.',
  );
});

describe('an answer', () => {
  test('is read aloud', () => {
    expect(heard('fork', answer({ hits: [hit] }))).toBe('1 file with “fork”');
    expect(heard('fork', answer({ hits: [hit, hit], more: true }))).toBe(
      'More than 2 files with “fork”',
    );
    expect(heard('fork', answer())).toBe('Nothing says “fork”');
  });
  test('that is empty helps', () => {
    expect(advice(answer(), rest)).toBe('Try fewer letters, or another word.');
    expect(advice(answer({ instead: 'deadlock' }), rest)).toMatch(/close to it/);
    expect(advice(answer({ alone: [{ word: 'a', files: 2 }] }), rest)).toMatch(/never in one/);
    expect(advice(answer({ instead: 'deadlock' }), working)).toMatch(/Not all files are read/);
  });
  test('to a very long question stays short', () => {
    expect(nothing('a word '.repeat(90)).length).toBeLessThan(60);
  });
});

test('the sheet beside a name says what it is', () => {
  expect(sheet('lecture-04.pdf')).toEqual({ kind: 'pdf', type: 'PDF' });
  expect(sheet('Philosophers.java')).toEqual({ kind: 'code', type: 'JAVA' });
  expect(sheet('Makefile')).toEqual({ kind: 'code', type: 'TEXT' });
  expect(sheet('scene.blueprint')).toEqual({ kind: 'code', type: 'TEXT' });
});

test('a folder says how it is', () => {
  expect(about(folder())).toBe('1,204 files can be found.');
  expect(about(folder({ there: false }))).toMatch(/^Not there now/);
  expect(aboutPhotos(folder({ unread: 1 }))).toMatch(/^1 photo or scan in here/);
  expect(aboutPhotos(folder({ unread: 38 }))).toMatch(/^38 photos and scans/);
  expect(aboutPhotos(folder({ photos: true, unread: 38 }))).toMatch(/^Whiteboards/);
});

test('what was added is named, and what was refused has a reason', () => {
  const why = 'This one is searched already.';
  expect(added(['notes'], [])).toBe('notes added.');
  expect(added(['notes', 'code'], [{ why }])).toBe(`notes and code added. ${why}`);
  expect(added([], [{ why }, { why }])).toBe(`2 could not be added. ${why}`);
});

test('a file is named by its way from the folder', () => {
  expect(below('C:\\OS', 'C:\\OS\\old\\marks.pdf')).toBe('old\\marks.pdf');
  // A folder whose name only begins the same, and a file that was added alone.
  expect(below('C:\\OS', 'C:\\OS 2\\a.pdf')).toBe('a.pdf');
  expect(below('C:\\chat.txt', 'C:\\chat.txt')).toBe('chat.txt');
});

import { describe, expect, it } from 'vitest';
import type { FoundFile } from '../core/core';
import { formatOfName } from '../core/formats';
import { leftOut, roomFor } from './route';

const file = (name: string, over: Partial<FoundFile> = {}): FoundFile => ({
  path: `C:\\${name}`,
  name,
  bytes: 1000,
  format: formatOfName(name),
  paper: name.endsWith('.pdf') ? 'pdf' : name.endsWith('.docx') ? 'word' : null,
  trouble: null,
  ...over,
});
const unknown = (name: string) => file(name, { trouble: 'unknown' });

describe('which room opens', () => {
  it('stays the post room there, for everything that can be sent', () => {
    expect(roomFor([file('a.jpg')], 'share')).toBe('share');
    expect(roomFor([file('a.pdf'), file('b.mp3')], 'share')).toBe('share');
    expect(roomFor([file('b.mp3')], 'share')).toBe('convert');
    expect(roomFor([file('b.docx')], 'share')).toBe('documents');
    expect(roomFor([unknown('b.xyz')], 'share')).toBe('share');
  });

  it('is the office for papers and the workshop for the rest', () => {
    expect(roomFor([file('a.pdf')], 'convert')).toBe('documents');
    expect(roomFor([file('a.jpg')], 'convert')).toBe('convert');
    // Something here can be converted, so nobody has to go back for it.
    expect(roomFor([file('a.jpg'), file('a.pdf')], 'convert')).toBe('convert');
  });

  it('stays the office there, where a photo is a page', () => {
    expect(roomFor([file('a.jpg')], 'documents')).toBe('documents');
    expect(roomFor([file('a.jpg'), file('b.mp4')], 'documents')).toBe('documents');
    expect(roomFor([file('b.mp4')], 'documents')).toBe('convert');
    expect(roomFor([unknown('b.xyz')], 'documents')).toBe('documents');
  });
});

describe('what was left out', () => {
  it('has its own words in the post room', () => {
    expect(leftOut([file('a.mp3'), file('b.docx'), file('c.gif')], 'share')).toBe(
      'Left out: a.mp3, because it belongs in Convert. b.docx, because it belongs in Documents. c.gif, because Quintray can make a GIF, but it cannot change one.',
    );
  });

  it('says why, and where it belongs', () => {
    expect(leftOut([], 'documents')).toBe('');
    expect(leftOut([file('a.mp4')], 'documents')).toBe(
      'Left out: a.mp4, because it belongs in Convert.',
    );
    expect(leftOut([file('a.pdf'), file('b.docx')], 'convert')).toBe(
      'Left out: a.pdf and b.docx, because they belong in Documents.',
    );
    expect(leftOut([unknown('a.xyz')], 'documents')).toBe(
      'Left out: a.xyz, because this room only knows documents and photos of pages.',
    );
  });

  it('says what to do about a password and an old Word file', () => {
    expect(leftOut([file('a.docx', { trouble: 'password' })], 'documents')).toBe(
      'Left out: a.docx, because it has a password. Save a copy without one, and bring that.',
    );
    expect(leftOut([file('a.doc', { trouble: 'old-office' })], 'documents')).toBe(
      'Left out: a.doc, because it is in the format from before 2007. Open it in Office and save it in the new one.',
    );
  });
});

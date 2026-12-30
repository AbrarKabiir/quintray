import { describe, expect, it } from 'vitest';
import type { FoundFile, JobState } from '../core/core';
import { onDesk } from './onDesk';
import { add, begin, type Sheet, USUAL, type Wanted } from './papers';

const file = (name: string): FoundFile => ({
  path: `C:\\${name}`,
  name,
  bytes: 1,
  format: name.endsWith('.png') ? 'png' : null,
  paper: name.endsWith('.pdf') ? 'pdf' : name.endsWith('.docx') ? 'word' : null,
  trouble: null,
});
const sheets = (...names: string[]): Sheet[] => add([], names.map(file)).sheets;
const done: JobState = { is: 'done', path: 'C:\\out\\new.docx', proof: '', notes: [] };
const deskAfter = (wanted: Wanted, those: Sheet[], state: JobState = done) => {
  const desk = { sheets: those, wanted, choices: USUAL, places: [] };
  return onDesk(
    those,
    begin(desk, true).map((job) => ({ ...job, state })),
    wanted,
  );
};
const labels = (all: readonly { label: string }[]) => all.map(({ label }) => label);

describe('the desk in the house', () => {
  it('shows the papers that the work takes', () => {
    const three = sheets('a.docx', 'b.pdf', 'c.pdf');
    expect(labels(onDesk(three, [], 'join').papers)).toEqual(['PDF', 'PDF']);
    expect(labels(onDesk(three, [], 'to-pdf').papers)).toEqual(['DOCX']);
    expect(onDesk(sheets('my notes.v2.pdf'), [], 'split').papers[0]?.name).toBe('my notes.v2');
    expect(onDesk([], [], 'read')).toEqual({ papers: [], made: [], bound: false, scans: false });
  });

  it('shows what was made only when it is there', () => {
    const one = sheets('a.pdf');
    expect(deskAfter('to-word', one, { is: 'checking' }).made).toEqual([]);
    expect(deskAfter('to-word', one, { is: 'cancelled' }).made).toEqual([]);
    expect(deskAfter('to-word', one).made).toMatchObject([{ label: 'DOCX', name: 'new' }]);
    expect(labels(deskAfter('split', one).made)).toEqual(['PDF', 'PDF']);
    expect(labels(deskAfter('read', one).made)).toEqual(['TEXT']);
  });

  it('binds what became one file, and opens the scanner for a scan', () => {
    expect(deskAfter('join', sheets('a.pdf', 'b.pdf')).bound).toBe(true);
    expect(deskAfter('album', sheets('a.png', 'b.png'))).toMatchObject({ bound: true });
    expect(labels(onDesk(sheets('a.png'), [], 'album').papers)).toEqual(['PNG']);
    expect(onDesk(sheets('a.png'), [], 'read').scans).toBe(true);
  });
});

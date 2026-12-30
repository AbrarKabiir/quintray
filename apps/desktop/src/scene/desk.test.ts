import { describe, expect, it } from 'vitest';
import { DESK_SPACES, type DeskPaper, EMPTY_DESK, placeOnDesk } from './desk';

const papers = (n: number, label = 'PDF'): DeskPaper[] =>
  Array.from({ length: n }, (_, i) => ({ id: `${label}${i}`, label, name: '' }));
const desk = (over: Partial<typeof EMPTY_DESK>) => placeOnDesk({ ...EMPTY_DESK, ...over });
const labels = (over: Partial<typeof EMPTY_DESK>) => desk(over).map(({ label }) => label);

describe('papers on the desk', () => {
  it('are blank while nothing is there, because the scene shows only real files', () => {
    expect(labels({}).map((label) => label.trim())).toEqual(['', '']);
    expect(labels({ papers: papers(1) })).toEqual(['PDF']);
  });

  it('are three at most', () => {
    expect(desk({ papers: papers(40) })).toHaveLength(3);
    expect(desk({ papers: papers(40), made: papers(9, 'NEW') })).toHaveLength(3);
    expect(DESK_SPACES).toBeGreaterThan(3);
  });

  it('have what was made of them beside them', () => {
    expect(labels({ papers: papers(1), made: papers(1, 'DOCX') })).toEqual(['PDF', 'DOCX']);
    // Of many papers, one makes room for the new file.
    expect(labels({ papers: papers(5), made: papers(1, 'DOCX') })).toEqual(['PDF', 'PDF', 'DOCX']);
  });

  it('are one bundle after a join, with the new one in front', () => {
    const bundle = desk({ papers: papers(3, 'JPG'), made: papers(1), bound: true });
    expect(bundle.map(({ label }) => label)).toEqual(['PDF', 'JPG', 'JPG']);
    const [front, , back] = bundle;
    expect(front?.at[2]).toBeGreaterThan(back?.at[2] ?? 1);
    expect(Math.abs((front?.at[0] ?? 0) - (back?.at[0] ?? 1))).toBeLessThan(0.1);
  });

  it('stand at the scanner when they are read, with the text beside', () => {
    const [scan, text] = desk({
      papers: papers(4, 'SCAN'),
      made: papers(1, 'TEXT'),
      scans: true,
    });
    expect(scan?.at[0]).toBeGreaterThan(0.3);
    expect(text?.label).toBe('TEXT');
    expect(desk({ papers: papers(1, 'SCAN'), scans: true })).toHaveLength(1);
  });

  it('never stand in each other', () => {
    for (const n of [2, 3]) {
      const xs = desk({ papers: papers(n) }).map(({ at }) => at[0]);
      for (let i = 1; i < n; i++) expect((xs[i] ?? 0) - (xs[i - 1] ?? 0)).toBeGreaterThan(0.25);
    }
  });
});

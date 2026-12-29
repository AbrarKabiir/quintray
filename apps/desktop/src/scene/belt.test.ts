import { describe, expect, it } from 'vitest';
import { type BeltFile, placeOnBelt } from './belt';

const file = (id: string, state: BeltFile['state']): BeltFile => ({ id, state, label: 'JPG' });

describe('files on the belt', () => {
  it('is empty without files', () => {
    expect(placeOnBelt([])).toEqual([]);
  });

  it('queues waiting files on the left, the next one closest to the machine', () => {
    const [a, b] = placeOnBelt([file('a', 'waiting'), file('b', 'waiting')]);
    expect(a?.x).toBeLessThan(-0.3);
    expect(b?.x).toBeLessThan(a?.x ?? 0);
  });

  it('puts the file being converted inside the machine', () => {
    const [a] = placeOnBelt([file('a', 'working')]);
    expect(a?.x).toBe(0);
  });

  it('sends a finished file out on the right with a green label', () => {
    const [a] = placeOnBelt([file('a', 'passed')]);
    expect(a?.x).toBeGreaterThan(0.3);
    expect(a?.colour).toBe('#17633d');
  });

  it('sends a failed file back to the left with a red label', () => {
    const [a] = placeOnBelt([file('a', 'failed')]);
    expect(a?.x).toBeLessThan(-0.3);
    expect(a?.colour).toBe('#a3202a');
  });

  it('never shows more than three waiting, one inside and three finished', () => {
    const many = [
      ...Array.from({ length: 20 }, (_, i) => file(`p${i}`, 'passed')),
      ...Array.from({ length: 5 }, (_, i) => file(`w${i}`, 'working')),
      ...Array.from({ length: 20 }, (_, i) => file(`q${i}`, 'waiting')),
    ];
    const placed = placeOnBelt(many);
    expect(placed.filter((p) => p.x < -0.3)).toHaveLength(3);
    expect(placed.filter((p) => p.x === 0)).toHaveLength(1);
    expect(placed.filter((p) => p.x > 0.3)).toHaveLength(3);
    // The newest finished file is the one that just came out.
    expect(placed.map((p) => p.id)).toContain('p19');
  });
});

import type { BufferGeometry } from 'three';
import { describe, expect, it } from 'vitest';
import { type Part, partsOfTheHouse } from './parts';

const parts = partsOfTheHouse();
const triangles = (g: BufferGeometry) => (g.index ?? g.getAttribute('position')).count / 3;

// Counted as Three.js counts it in `renderer.info`, which is how the limits in SPEC section 6 were
// measured on the preview: every shape on screen, without the shadow picture.
const sum = (count: (part: Part) => number) =>
  parts.reduce((all, part) => all + part.copies * count(part), 0);

describe('the scene stays small', () => {
  // Winter and summer are both on screen while one fades into the other, so both are counted.
  it('needs at most 100 draw calls', () => {
    expect(sum(() => 1)).toBeLessThanOrEqual(100);
  });

  it('needs at most 100,000 triangles', () => {
    expect(sum((part) => triangles(part.shape))).toBeLessThanOrEqual(100_000);
  });

  it('keeps everything that stands still in one mesh per room', () => {
    for (const room of ['convert', 'documents', 'share', 'find', 'study']) {
      expect(parts.filter((part) => part.name === `${room} room`)).toHaveLength(1);
    }
  });
});

describe('every shape can be drawn', () => {
  it.each(parts.map((part) => [part.name, part.shape] as const))('%s', (_, shape) => {
    for (const name of ['position', 'normal', 'color', 'lamp']) {
      const values = shape.getAttribute(name)?.array;
      expect(values, name).toBeDefined();
      expect(values?.every(Number.isFinite), name).toBe(true);
    }
  });

  it('looks the same every time it is built', () => {
    const again = partsOfTheHouse();
    for (const [i, part] of parts.entries()) {
      expect(again[i]?.shape.getAttribute('position').array).toEqual(
        part.shape.getAttribute('position').array,
      );
    }
  });
});

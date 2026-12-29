import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { airOf, lookOf, pictureName, SEASONS, TOOLS } from './seasons';

describe('two seasons, five lights', () => {
  it('has a sky and a still house for every tool in every season', () => {
    for (const season of SEASONS) {
      for (const tool of TOOLS) {
        const name = pictureName(tool, season);
        expect(existsSync(`../../design/skies/${name}`), name).toBe(true);
        expect(existsSync(`src/scene/still/${name}`), name).toBe(true);
      }
    }
  });

  it('always snows in winter', () => {
    for (const tool of TOOLS) expect(airOf(tool, 'winter')).toBe('snow');
  });

  it('has seeds by day and fireflies in the night of Find in summer', () => {
    for (const tool of TOOLS) {
      expect(airOf(tool, 'summer')).toBe(tool === 'find' ? 'fireflies' : 'seeds');
    }
  });

  it('gives every light a full set of colours', () => {
    for (const season of SEASONS) {
      for (const tool of TOOLS) {
        const look = lookOf(tool, season);
        expect(look.sky).toHaveLength(4);
        for (const colour of [...look.sky, ...look.ground, look.key]) {
          expect(colour).toMatch(/^#[0-9a-f]{6}$/);
        }
      }
    }
  });
});

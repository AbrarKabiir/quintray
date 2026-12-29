import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { airOf, lookOf, SEASONS, skyFile, TOOLS } from './seasons';

describe('two seasons, five lights', () => {
  it('has a sky picture for every tool in every season', () => {
    for (const season of SEASONS) {
      for (const tool of TOOLS) {
        expect(existsSync(`../../design/skies/${skyFile(tool, season)}`)).toBe(true);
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

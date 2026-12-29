import { Color } from 'three';
import { lookOf, type Season, type Tool } from './seasons';

/** The light over the valley for one tool in one season. */
export interface Mood {
  key: Color;
  sky: Color;
  ground: Color;
  field: Color;
  lamps: number;
  keyPower: number;
  skyPower: number;
  fillPower: number;
}

const between = (a: string, b: string, t: number) => new Color(a).lerp(new Color(b), t);

export function moodOf(tool: Tool, season: Season): Mood {
  const { sky, ground, key, night } = lookOf(tool, season);
  const colours = { key: new Color(key), ground: new Color(ground[0]) };
  if (season === 'winter') {
    return {
      ...colours,
      sky: between(sky[2], sky[1], 0.35),
      field: between(ground[0], '#ffffff', 0.42),
      lamps: 1.12,
      keyPower: 2.9,
      skyPower: 1.75,
      fillPower: 1.2,
    };
  }
  return {
    ...colours,
    sky: between(sky[1], '#ffffff', night ? 0.1 : 0.45),
    field: between(ground[0], ground[1], 0.12),
    ...(night
      ? { lamps: 1.05, keyPower: 1.7, skyPower: 1.5, fillPower: 0.9 }
      : { lamps: 0.5, keyPower: 3.1, skyPower: 1.35, fillPower: 0.5 }),
  };
}

export const copyMood = (m: Mood): Mood => ({
  ...m,
  key: m.key.clone(),
  sky: m.sky.clone(),
  ground: m.ground.clone(),
  field: m.field.clone(),
});

const COLOURS = ['key', 'sky', 'ground', 'field'] as const;
const POWERS = ['lamps', 'keyPower', 'skyPower', 'fillPower'] as const;

/** Writes the light `t` of the way from `a` to `b` into `out`, without making new objects. */
export function mixMood(out: Mood, a: Mood, b: Mood, t: number): void {
  for (const name of COLOURS) out[name].lerpColors(a[name], b[name], t);
  for (const name of POWERS) out[name] = a[name] + (b[name] - a[name]) * t;
}

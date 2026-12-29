import type { BufferGeometry } from 'three';
import { box, Kit, softBox, tube } from '../kit';
import { BACK, METAL, PAPER, QUARTER } from '../measures';
import { roomBox } from '../shell';
import { hangingLamp, lampOf, rug, shelf, table } from './furniture';

/** The office. Its papers are blank until the tool is built, because the scene shows real files only. */
export function documentsRoom(): BufferGeometry {
  const k = new Kit(37);
  roomBox(k, '#e6b548');
  rug(k, 0, 0.34, 0.44, '#7d4b2f', '#f6e2b0');
  table(k, 0, 0.14, 1.5, 0.52, 0.3);
  cabinet(k);
  binders(k);
  scanner(k);
  stapler(k);
  paper(k, -0.47, 0.12, 0.2, 0.04, '#c5303a');
  paper(k, -0.06, 0.24, -0.04, -0.03, '#2b5fb4');
  hangingLamp(k, -0.1, 0.94, 0.2);
  return k.build(lampOf(-0.05, 0.86, 0.3));
}

function cabinet(k: Kit) {
  k.add(softBox(0.34, 0.88, 0.34), '#5f7f74', [-0.6, 0.44, BACK + 0.2]);
  for (const [i, colour] of ['#c8473a', '#3d6fb5', '#e9825e', PAPER].entries()) {
    const y = 0.77 - i * 0.215;
    k.add(softBox(0.29, 0.19, 0.02, 0.008), '#6f9185', [-0.6, y, BACK + 0.375]);
    k.add(box(0.13, 0.06, 0.01), colour, [-0.6, y + 0.04, BACK + 0.39]);
    k.add(box(0.09, 0.018, 0.02), '#f3ead6', [-0.6, y - 0.045, BACK + 0.395]);
  }
}

function binders(k: Kit) {
  shelf(k, 0.22, 0.62, BACK + 0.12, 1.06);
  const colours = [
    '#c8473a',
    '#3d6fb5',
    PAPER,
    '#2f8f78',
    '#c8473a',
    '#e9825e',
    '#3d6fb5',
    PAPER,
    '#7d4b2f',
  ];
  for (const [i, colour] of colours.entries()) {
    const x = -0.23 + i * 0.112;
    k.add(softBox(0.1, 0.3, 0.17, 0.01), colour, [x, 0.785, BACK + 0.12], [0, 0, 0], {
      vary: 0.1,
    });
    k.add(box(0.062, 0.1, 0.006), colour === PAPER ? '#dcd2be' : PAPER, [x, 0.84, BACK + 0.208]);
    k.add(tube(0.017, 0.017, 0.006, 12), METAL, [x, 0.7, BACK + 0.208], [QUARTER, 0, 0]);
  }
}

function scanner(k: Kit) {
  k.add(softBox(0.54, 0.1, 0.42, 0.025), '#eef1f4', [0.42, 0.37, 0.14]);
  k.add(box(0.46, 0.008, 0.34), '#8fdcf5', [0.42, 0.421, 0.14], [0, 0, 0], { lit: 0.9 });
  k.add(softBox(0.1, 0.012, 0.05, 0.005), '#33405c', [0.63, 0.425, 0.32]);
  for (let i = 0; i < 3; i++) {
    k.add(tube(0.012, 0.012, 0.01, 10), '#c9d2dc', [0.25 + i * 0.05, 0.38, 0.352], [QUARTER, 0, 0]);
  }
  // The lid rests half open, turned around its back edge.
  const [c, s] = [Math.cos(-0.42), Math.sin(-0.42)];
  const lid = (y: number, z: number) =>
    [0.42, 0.428 + y * c - z * s, -0.07 + y * s + z * c] as const;
  k.add(softBox(0.54, 0.035, 0.42, 0.014), '#dfe4ea', lid(0.0175, 0.21), [-0.42, 0, 0]);
  k.add(box(0.46, 0.008, 0.34), '#ffffff', lid(-0.003, 0.21), [-0.42, 0, 0]);
}

function stapler(k: Kit) {
  k.add(softBox(0.17, 0.035, 0.06, 0.012), '#c8473a', [-0.62, 0.34, 0.32], [0, 0.35, 0]);
  k.add(softBox(0.17, 0.03, 0.05, 0.012), '#e06a55', [-0.62, 0.385, 0.32], [0, 0.35, 0.16]);
}

/** A standing page: a coloured band at the top, as on the red PDF and the blue Word page. */
function paper(k: Kit, x: number, z: number, turn: number, lean: number, colour: string) {
  const [w, h] = [0.36, 0.48];
  const y = 0.555;
  const [c, s] = [Math.cos(turn), Math.sin(turn)];
  const on = (a: number, up: number, out: number) =>
    [x + a * c + out * s, y + up, z - a * s + out * c] as const;
  const facing = [-0.08, turn, lean] as const;
  k.add(softBox(w, h, 0.03, 0.012), '#fff8ec', on(0, 0, 0), facing);
  k.add(box(w - 0.03, 0.14, 0.004), colour, on(0, 0.15, 0.004), facing);
  for (let i = 0; i < 6; i++) {
    const long = i === 5 ? 0.16 : 0.26 - (i % 2) * 0.03;
    k.add(
      box(long, 0.013, 0.004),
      '#a79f94',
      on(-0.02, 0.03 - i * 0.04, 0.015 + i * 0.0032),
      facing,
    );
  }
}

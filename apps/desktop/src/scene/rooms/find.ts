import { type BufferGeometry, CapsuleGeometry, Euler, TorusGeometry, Vector3 } from 'three';
import { ball, box, Kit, sheet, softBox, type Triple, tube } from '../kit';
import { BACK, PAPER, QUARTER, ROOM, WOOD } from '../measures';
import { roomBox } from '../shell';
import { lampOf } from './furniture';

const SPINES = [
  '#c8473a',
  '#e08a3c',
  '#fff0d8',
  '#2f8f78',
  '#e9825e',
  '#8fb4e8',
  '#7d4b2f',
  '#ef86a2',
];

/** The library: an open book under a magnifying glass. Nothing is marked on the page yet. */
export function findRoom(): BufferGeometry {
  const k = new Kit(43);
  roomBox(k, '#5a86d2');
  bookcase(k, -0.42, BACK + 0.13, 0.74, 0);
  bookcase(k, 0.36, BACK + 0.13, 0.8, 0);
  bookcase(k, ROOM.width / 2 - 0.13, -0.12, 0.82, -QUARTER);
  ladder(k);
  cardDrawers(k);
  // Reading stand
  k.add(tube(0.05, 0.07, 0.3, 16), WOOD, [0.06, 0.15, 0.34]);
  k.add(tube(0.19, 0.21, 0.03, 28), WOOD, [0.06, 0.02, 0.34]);
  k.add(softBox(0.86, 0.04, 0.56, 0.015), '#6b4630', [0.06, 0.355, 0.33], [0.62, 0, 0]);
  k.add(box(0.86, 0.05, 0.03), '#6b4630', [0.06, 0.215, 0.575], [0.62, 0, 0]);
  book(k);
  return k.build(lampOf(0, 0.86, 0.5));
}

function bookcase(k: Kit, x: number, z: number, width: number, turn: number) {
  const R = k.random;
  const [c, s] = [Math.cos(turn), Math.sin(turn)];
  const at = (a: number, y: number, b: number): Triple => [x + a * c + b * s, y, z - a * s + b * c];
  const facing = [0, turn, 0] as const;
  k.add(box(width, 0.98, 0.03), '#6b4630', at(0, 0.49, -0.09), facing);
  for (const side of [-1, 1]) {
    k.add(box(0.03, 0.98, 0.2), WOOD, at((side * width) / 2, 0.49, 0), facing);
  }
  for (let row = 0; row < 5; row++) {
    const y = 0.02 + row * 0.235;
    k.add(box(width, 0.025, 0.2), WOOD, at(0, y, 0), facing);
    if (row === 4) continue;
    let a = -width / 2 + 0.03;
    while (a < width / 2 - 0.05) {
      const thick = 0.028 + R() * 0.03;
      const high = 0.13 + R() * 0.065;
      if (R() > 0.06) {
        const colour = SPINES[Math.floor(R() * SPINES.length)] ?? PAPER;
        const lean = R() < 0.07 ? 0.14 : 0;
        k.add(
          box(thick, high, 0.13),
          colour,
          at(a + thick / 2, y + 0.013 + high / 2, 0.01),
          [0, turn, lean],
          { vary: 0.2 },
        );
      }
      a += thick + 0.003;
    }
  }
}

function ladder(k: Kit) {
  const pale = '#d9b48a';
  for (const a of [-0.1, 0.1]) {
    k.add(box(0.025, 1.0, 0.025), pale, [0.3 + a, 0.48, BACK + 0.42], [-0.24, 0, 0]);
  }
  for (let i = 0; i < 5; i++) {
    k.add(box(0.2, 0.02, 0.03), pale, [0.3, 0.12 + i * 0.18, BACK + 0.52 - i * 0.044]);
  }
}

function cardDrawers(k: Kit) {
  k.add(softBox(0.36, 0.42, 0.3, 0.02), WOOD, [-0.6, 0.21, 0.02]);
  for (let a = 0; a < 3; a++) {
    for (let b = 0; b < 3; b++) {
      const [x, y] = [-0.712 + a * 0.112, 0.08 + b * 0.128];
      k.add(softBox(0.1, 0.11, 0.02, 0.006), '#b98352', [x, y, 0.175], [0, 0, 0], { vary: 0.15 });
      k.add(box(0.05, 0.03, 0.006), PAPER, [x, y + 0.02, 0.188]);
      k.add(ball(0.011, 8), '#e6b548', [x, y - 0.025, 0.192]);
    }
  }
}

function book(k: Kit) {
  const tilt = 0.62 - QUARTER;
  // Points on the open page: `a` to the right, `up` the page, `out` towards the reader.
  const on = (a: number, up: number, out: number): Triple => {
    const p = new Vector3(a, up, out).applyEuler(new Euler(tilt, 0, 0));
    return [p.x + 0.06, p.y + 0.385, p.z + 0.35];
  };
  const flat = [tilt, 0, 0] as const;
  k.add(softBox(0.84, 0.55, 0.025, 0.01), '#a33d32', on(0, 0, 0), flat);
  const page = sheet(0.8, 0.5, 20, 1);
  const p = page.getAttribute('position');
  for (let i = 0; i < p.count; i++) p.setZ(i, pageHeight(p.getX(i)));
  page.computeVertexNormals();
  k.add(page, PAPER, on(0, 0, 0), flat);
  for (const side of [-1, 1]) {
    for (let i = 0; i < 9; i++) {
      const long = 0.24 + ((i * 7) % 4) * 0.018;
      const x = side * 0.215;
      const line = box(long, 0.009, 0.002);
      k.add(line, '#b3a999', on(x, 0.19 - i * 0.043, pageHeight(x) + 0.004), flat);
    }
  }
  const lens = [tilt + 0.1, 0.08, 0] as const;
  const at = [0.13, 0.03, 0.17] as const;
  const glass = '#e0a83e';
  k.add(new TorusGeometry(0.17, 0.026, 12, 44), glass, on(...at), lens);
  k.add(tube(0.158, 0.158, 0.004, 40), '#fdf6e6', on(...at), [lens[0] + QUARTER, 0.08, 0]);
  for (let i = 0; i < 3; i++) {
    const line = box(0.22 - (i === 1 ? 0 : 0.03), 0.024, 0.002);
    k.add(line, '#8f887e', on(at[0], at[1] + 0.07 - i * 0.07, at[2] + 0.004), lens);
  }
  const handle = new CapsuleGeometry(0.034, 0.2, 6, 12);
  k.add(handle, '#7d3b2a', on(at[0] + 0.22, at[1] - 0.22, at[2] - 0.03), [
    lens[0],
    0.08,
    Math.PI / 4,
  ]);
}

/** Paper of an open book rises from the fold and falls to the edge. */
function pageHeight(x: number): number {
  const u = Math.abs(x) / 0.4;
  return 0.036 + 0.045 * Math.sin(Math.min(1, u * 1.6) * QUARTER) * (1 - u * 0.55);
}

import { type BufferGeometry, TorusGeometry } from 'three';
import { ball, box, Kit, softBox, tube } from '../kit';
import { BACK, METAL, QUARTER } from '../measures';
import { roomBox } from '../shell';
import { lampOf } from './furniture';

const PAINTED = { lit: 0.62 };
const YELLOW = '#f2b33c';

/** The workshop: one machine on a belt. Files ride in on the left and out on the right. */
export function convertRoom(): BufferGeometry {
  const k = new Kit(23);
  roomBox(k, '#ea8d66', '#a9774c');
  belt(k);
  machine(k);
  tools(k);
  k.add(softBox(0.3, 0.13, 0.16, 0.02), '#c8473a', [-0.42, 0.07, 0.32]);
  k.add(box(0.31, 0.014, 0.17), '#8f2c24', [-0.42, 0.115, 0.32]);
  k.add(new TorusGeometry(0.05, 0.01, 6, 14, Math.PI), METAL, [-0.42, 0.13, 0.32]);
  k.add(softBox(0.26, 0.16, 0.22, 0.01), '#c99a63', [0.44, 0.08, 0.3], [0, 0.3, 0]);
  return k.build(lampOf(0, 1.0, 0.62));
}

function belt(k: Kit) {
  k.add(softBox(1.6, 0.08, 0.52, 0.03), '#4d586b', [0, 0.28, 0.14]);
  k.add(box(1.56, 0.014, 0.45), '#2b3140', [0, 0.324, 0.14]);
  for (let i = 0; i < 15; i++) {
    k.add(box(0.014, 0.008, 0.45), '#66728a', [-0.74 + i * 0.1057, 0.332, 0.14]);
  }
  for (let i = 0; i < 9; i++) {
    k.add(
      tube(0.026, 0.026, 0.012, 14),
      '#dfe5ec',
      [-0.7 + i * 0.175, 0.28, 0.402],
      [QUARTER, 0, 0],
    );
  }
  for (const x of [-0.7, 0.7]) {
    for (const z of [-0.06, 0.34]) k.add(box(0.05, 0.25, 0.05), '#39435a', [x, 0.125, z]);
  }
}

function machine(k: Kit) {
  k.add(softBox(0.54, 0.6, 0.48, 0.06), '#1f8a83', [0, 0.625, 0.1]);
  k.add(softBox(0.58, 0.06, 0.52, 0.025), '#156660', [0, 0.93, 0.1]);
  // Where files go in and out, with a rubber curtain.
  for (const side of [-1, 1]) {
    k.add(softBox(0.06, 0.5, 0.46, 0.02), YELLOW, [side * 0.28, 0.575, 0.1]);
    k.add(box(0.012, 0.43, 0.38), '#10151f', [side * 0.309, 0.555, 0.1]);
    for (let i = 0; i < 5; i++) {
      k.add(box(0.008, 0.16, 0.06), '#3a4152', [side * 0.318, 0.69, -0.05 + i * 0.075]);
    }
  }
  k.add(new TorusGeometry(0.17, 0.026, 12, 40), YELLOW, [0, 0.69, 0.345], [0, 0, 0], PAINTED);
  for (const [colour, x] of [
    ['#ff6b57', -0.1],
    ['#ffd45c', 0],
    ['#7ee08a', 0.1],
  ] as const) {
    k.add(ball(0.02, 10), colour, [x, 0.44, 0.345], [0, 0, 0], { lit: 1.8 });
  }
  // Pipe and warning light
  k.add(tube(0.05, 0.05, 0.13, 16), '#c9d2dc', [-0.12, 1.0, 0.02]);
  k.add(tube(0.04, 0.04, 0.1, 16), '#ff8a4a', [0.13, 0.99, 0.12], [0, 0, 0], { lit: 2.4 });
  k.add(ball(0.04, 12), '#ff8a4a', [0.13, 1.03, 0.12], [0, 0, 0], { lit: 2.4 });
}

function tools(k: Kit) {
  const z = BACK + 0.06;
  k.add(softBox(0.5, 0.38, 0.02, 0.01), '#f7ecd8', [-0.53, 0.79, BACK + 0.03]);
  // Hammer, spanner, screwdriver
  k.add(box(0.025, 0.2, 0.02), '#8a5a38', [-0.68, 0.76, z]);
  k.add(box(0.12, 0.05, 0.035), '#4d586b', [-0.68, 0.88, z]);
  k.add(box(0.028, 0.2, 0.018), '#7f8da3', [-0.52, 0.78, z]);
  k.add(new TorusGeometry(0.034, 0.015, 8, 16, 4.6), '#7f8da3', [-0.52, 0.9, z], [0, 0, -0.75]);
  k.add(tube(0.022, 0.018, 0.11, 12), '#c8473a', [-0.37, 0.86, z]);
  k.add(tube(0.008, 0.008, 0.13, 8), '#cfd6df', [-0.37, 0.74, z]);
}

/** The two gears on the wall. They turn, so they are shapes of their own. */
export const GEARS = [
  { radius: 0.17, teeth: 10, colour: YELLOW, at: [0.46, 0.83, BACK + 0.07] },
  { radius: 0.11, teeth: 7, colour: '#e9edf2', at: [0.69, 0.7, BACK + 0.07] },
] as const;

export function gear({ radius: r, teeth, colour }: (typeof GEARS)[number]): BufferGeometry {
  const k = new Kit(29);
  const flat = [QUARTER, 0, 0] as const;
  k.add(tube(r * 0.84, r * 0.84, 0.045, 28), colour, [0, 0, 0], flat, PAINTED);
  for (let i = 0; i < teeth; i++) {
    const a = (i / teeth) * Math.PI * 2;
    const at = [Math.cos(a) * r * 0.9, Math.sin(a) * r * 0.9, 0] as const;
    k.add(box(r * 0.34, r * 0.3, 0.045), colour, at, [0, 0, a], PAINTED);
  }
  for (let i = 0; i < 5; i++) {
    const a = (i / 5) * Math.PI * 2;
    const at = [Math.cos(a) * r * 0.5, Math.sin(a) * r * 0.5, 0] as const;
    k.add(tube(r * 0.15, r * 0.15, 0.05, 12), '#7d4b2f', at, flat, { lit: 0.4 });
  }
  k.add(tube(r * 0.2, r * 0.2, 0.07, 16), '#fff0d8', [0, 0, 0], flat, PAINTED);
  return k.build();
}

/** The card a file rides on. Its face with the file type is a drawn picture in front of it. */
export const CARD = { width: 0.34, height: 0.43 } as const;

export function card(): BufferGeometry {
  return new Kit(31)
    .add(softBox(CARD.width, CARD.height, 0.03, 0.012), '#fff8ec', [0, 0, 0], [0, 0, 0], {
      lit: 0.3,
    })
    .build();
}

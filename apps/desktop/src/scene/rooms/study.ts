import { type BufferGeometry, PlaneGeometry, TorusGeometry } from 'three';
import { FLASH_FRONTS } from '../faces';
import { ball, box, Kit, sheet, softBox, type Triple, tube } from '../kit';
import {
  ATTIC_HALF_WIDTH,
  BACK,
  METAL,
  PAPER,
  QUARTER,
  ROOF_HALF,
  ROOF_RISE,
  ROOM,
  TRIM,
} from '../measures';
import { lampOf, table } from './furniture';

/** The attic. The chalk, the cards of today and the cap move, so they are on their own. */
export function studyRoom(): BufferGeometry {
  const k = new Kit(47);
  const w = ATTIC_HALF_WIDTH;
  const flat = [QUARTER, 0, 0] as const;
  for (let i = 0; i < 18; i++) {
    const board = sheet((w * 2) / 18 - 0.006, ROOM.depth, 2, 8);
    k.add(board, '#c08a5a', [-w + ((i + 0.5) * w * 2) / 18, 0.004, 0], [-QUARTER, 0, 0], {
      vary: 0.22,
    });
  }
  k.add(box(w * 2, 0.03, ROOM.depth), '#7a5134', [0, -0.012, 0]);
  const strips = 16;
  for (let i = 0; i < strips; i++) {
    const x = -w + ((i + 0.5) * w * 2) / strips;
    const h = Math.max(0.05, underRoof(x) - 0.1);
    const colour = i % 2 ? '#dd8a9f' : '#e39bac';
    k.add(sheet((w * 2) / strips, h, 2, 8), colour, [x, h / 2, BACK + 0.012]);
  }
  roundWindow(k);
  blackboard(k);
  table(k, 0.62, 0.2, 0.84, 0.46, 0.24);
  k.add(softBox(0.3, 0.05, 0.24, 0.01), '#2f8f78', [-0.62, 0.03, 0.42], [0, 0.3, 0]);
  k.add(softBox(0.27, 0.05, 0.22, 0.01), '#f2b33c', [-0.62, 0.08, 0.42], [0, 0.1, 0]);
  schoolBag(k);
  pileOfBooks(k);
  k.add(softBox(0.2, 0.05, 0.05, 0.02), '#3f8f86', [-0.6, 0.13, 0.42], [0, 0.4, 0]);
  for (const [x, colour, turn] of [
    [-0.14, '#f2b33c', 0.2],
    [-0.1, '#3d6fb5', -0.35],
  ] as const) {
    k.add(tube(0.01, 0.01, 0.17, 6), colour, [x, 0.012, 0.5], [0, turn, flat[0]]);
  }
  for (let i = 0; i < 13; i++) {
    const t = i / 12;
    const x = -1.02 + 2.04 * t;
    const y = underRoof(x) - 0.16 - 0.05 * Math.sin(t * Math.PI * 4) ** 2;
    k.add(ball(0.022, 7), '#fff0c0', [x, y, 0.2], [0, 0, 0], { lit: 4 });
  }
  return k.build(lampOf(0, 0.95, 0.5, ATTIC_HALF_WIDTH));
}

const underRoof = (x: number) => (1 - Math.abs(x) / ROOF_HALF) * ROOF_RISE;

function roundWindow(k: Kit) {
  const round = [QUARTER, 0, 0] as const;
  k.add(tube(0.15, 0.15, 0.04, 28), TRIM, [0, 0.96, BACK + 0.03], round);
  k.add(tube(0.118, 0.118, 0.045, 28), '#33508f', [0, 0.96, BACK + 0.035], round, { lit: 0.5 });
  k.add(tube(0.035, 0.035, 0.05, 16), '#fff5d8', [0.045, 0.995, BACK + 0.036], round, { lit: 3 });
  k.add(box(0.24, 0.012, 0.02), TRIM, [0, 0.96, BACK + 0.065]);
  k.add(box(0.012, 0.24, 0.02), TRIM, [0, 0.96, BACK + 0.065]);
}

function blackboard(k: Kit) {
  const frame = '#b98352';
  k.add(softBox(1.2, 0.57, 0.03, 0.012), frame, [-0.14, 0.47, BACK + 0.06]);
  k.add(box(1.16, 0.48, 0.004), '#2c4a42', [-0.14, 0.48, BACK + 0.077]);
  k.add(box(1.0, 0.03, 0.08), frame, [-0.14, 0.18, BACK + 0.09]);
  for (const [x, colour] of [
    [-0.5, '#ffffff'],
    [-0.4, '#ffd45c'],
    [-0.3, '#ff9fb4'],
  ] as const) {
    k.add(tube(0.012, 0.012, 0.07, 8), colour, [x, 0.207, BACK + 0.1], [0, 0, QUARTER]);
  }
  k.add(softBox(0.13, 0.045, 0.05, 0.01), '#c8473a', [0.1, 0.217, BACK + 0.1]);
}

function schoolBag(k: Kit) {
  k.add(softBox(0.3, 0.34, 0.17, 0.06), '#3d6fb5', [-0.98, 0.17, -0.1], [0, 0.4, 0]);
  k.add(softBox(0.22, 0.16, 0.06, 0.03), '#5b8bd0', [-0.94, 0.12, 0], [0, 0.4, 0]);
  const strap = new TorusGeometry(0.05, 0.014, 6, 14, Math.PI);
  k.add(strap, '#2a4f86', [-0.98, 0.33, -0.1], [0, 0.4, 0]);
}

function pileOfBooks(k: Kit) {
  for (const [i, colour] of ['#c8473a', '#2f8f78', '#f2b33c'].entries()) {
    const at = [0.87, 0.285 + i * 0.05, 0.08] as const;
    const turn = [0, 0.2 - i * 0.25, 0] as const;
    const narrower = 0.02 * (i % 2);
    k.add(box(0.28 - narrower, 0.05, 0.2), colour, at, turn);
    k.add(box(0.27 - narrower, 0.036, 0.202), PAPER, [at[0] + 0.006, at[1], at[2]], turn);
  }
}

/** On top of the books, until the last card of the day is answered. */
export const CAP_AT: Triple = [0.87, 0.408, 0.08];

export function graduationCap(): BufferGeometry {
  const gold = '#ffd45c';
  return new Kit(48)
    .add(tube(0.09, 0.1, 0.08, 20), METAL, [0, 0.04, 0], [0, 0, 0], { lit: 0.6 })
    .add(box(0.3, 0.018, 0.3), METAL, [0, 0.09, 0], [0, 0.6, 0], { lit: 0.75 })
    .add(tube(0.014, 0.014, 0.02, 10), gold, [0, 0.105, 0], [0, 0, 0], { lit: 1 })
    .add(box(0.13, 0.008, 0.012), gold, [0.06, 0.104, 0.05], [0, -0.7, 0], { lit: 1 })
    .add(tube(0.008, 0.02, 0.1, 8), gold, [0.115, 0.055, 0.105], [0, 0, 0], { lit: 1 })
    .build();
}

/** Just in front of the board, so that nothing flickers. */
export const BOARD_AT: Triple = [-0.14, 0.48, BACK + 0.0801];
export const blackboardFace = () => new PlaneGeometry(1.16, 0.48);

/** A card with a question on its front and an answer on its back, cut out of one drawn picture. */
export function flashCard(number: number): BufferGeometry {
  const card = box(0.36, 0.25, 0.014);
  const uv = card.getAttribute('uv');
  const parts = FLASH_FRONTS.length + 1;
  // Three.js makes the sides of a box in this order: right, left, top, bottom, front, back.
  for (let corner = 0; corner < uv.count; corner++) {
    const side = Math.floor(corner / 4);
    const part = side === 5 ? parts - 1 : number % FLASH_FRONTS.length;
    // The edges have the colour of the paper, which is right at the rim of the picture.
    const [u, v] = side < 4 ? [0.02, 0.02] : [uv.getX(corner), uv.getY(corner)];
    uv.setXY(corner, (part + 0.004 + u * 0.992) / parts, v);
  }
  return card;
}

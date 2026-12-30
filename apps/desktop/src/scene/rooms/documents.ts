import { type BufferGeometry, PlaneGeometry, TorusGeometry } from 'three';
import { box, Kit, softBox, type Triple, tube } from '../kit';
import { BACK, METAL, PAPER, QUARTER } from '../measures';
import { roomBox } from '../shell';
import { hangingLamp, lampOf, rug, shelf, table } from './furniture';

/** The office. The papers, the clip and the lid of the scanner move, so they are apart. */
export function documentsRoom(): BufferGeometry {
  const k = new Kit(37);
  roomBox(k, '#e6b548');
  rug(k, 0, 0.34, 0.44, '#7d4b2f', '#f6e2b0');
  table(k, 0, 0.14, 1.5, 0.52, 0.3);
  cabinet(k);
  binders(k);
  scanner(k);
  stapler(k);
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
}

function stapler(k: Kit) {
  k.add(softBox(0.17, 0.035, 0.06, 0.012), '#c8473a', [-0.62, 0.34, 0.32], [0, 0.35, 0]);
  k.add(softBox(0.17, 0.03, 0.05, 0.012), '#e06a55', [-0.62, 0.385, 0.32], [0, 0.35, 0.16]);
}

// ---- what moves there: see OfficeDesk ----

const SHEET = { width: 0.36, height: 0.48 } as const;

/** A standing page. Its face with the name is a drawn picture in front of it. */
export const deskSheet = (): BufferGeometry =>
  new Kit(38)
    .add(softBox(SHEET.width, SHEET.height, 0.03, 0.012), '#fff8ec', [0, 0, 0], [0, 0, 0], {
      lit: 0.3,
    })
    .build();
export const deskSheetFace = () => new PlaneGeometry(SHEET.width - 0.03, SHEET.height - 0.03);

/** The back edge of the scanner. The lid turns around it. */
export const HINGE: Triple = [0.42, 0.428, -0.07];

export const lid = (): BufferGeometry =>
  new Kit(39)
    .add(softBox(0.54, 0.035, 0.42, 0.014), '#dfe4ea', [0, 0.0175, 0.21], [0, 0, 0], { lit: 0.5 })
    .add(box(0.46, 0.008, 0.34), '#ffffff', [0, -0.003, 0.21], [0, 0, 0], { lit: 0.7 })
    .build();

/** The light that passes under the lid once. */
export const light = () => box(0.026, 0.012, 0.34);

/** Holds what has become one. */
export function clip(): BufferGeometry {
  const k = new Kit(40);
  k.add(softBox(0.16, 0.07, 0.09, 0.01), '#2a3040', [0, 0, 0], [0, 0, 0], { lit: 0.4 });
  for (const side of [-1, 1]) {
    const ring = new TorusGeometry(0.03, 0.007, 6, 14);
    k.add(ring, '#cfd6df', [0, 0.055, side * 0.03], [0.3 * side, 0, 0], { lit: 0.7 });
  }
  return k.build();
}

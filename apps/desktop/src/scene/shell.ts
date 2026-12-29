import { type BufferGeometry, ConeGeometry, ExtrudeGeometry, Shape, Vector2 } from 'three';
import { box, Kit, sheet, softBox, tube } from './kit';
import {
  FLOORS,
  LAMP_YELLOW,
  METAL,
  onRoof,
  PINES,
  QUARTER,
  RED,
  ROOF_LENGTH,
  ROOF_RISE,
  ROOF_TILT,
  ROOF_TOP,
  ROOM,
  SLATE,
  TRIM,
  WOOD,
} from './measures';

const WINDOW_GLOW = { lit: 1.5 };

/** Walls, floors, roof, chimney and the few things that stand outside in both seasons. */
export function shell(): BufferGeometry {
  const k = new Kit(3);
  base(k);
  walls(k);
  backWindows(k);
  roof(k);
  chimney(k);
  outside(k);
  return k.build();
}

function base(k: Kit) {
  for (let i = 0; i < 13; i++) {
    k.add(softBox(0.3, 0.2, 0.12, 0.03), '#8d8a92', [-1.8 + i * 0.3, 0.1, 0.8], [0, 0, 0], {
      vary: 0.25,
    });
  }
  k.add(box(3.62, 0.18, 1.66), '#77747e', [0, 0.09, -0.04]);
  for (const y of FLOORS) k.add(box(3.6, 0.07, 1.66), WOOD, [0, y - 0.045, -0.02]);
}

function walls(k: Kit) {
  for (const side of [-1, 1]) {
    for (let i = 0; i < 15; i++) {
      const y = FLOORS[0] + 0.06 + i * 0.155;
      k.add(box(0.07, 0.152, 1.62), RED, [side * 1.76, y, -0.02], [0, 0, 0], { vary: 0.16 });
    }
    for (const y of [0.78, 1.94]) {
      k.add(box(0.05, 0.52, 0.5), TRIM, [side * 1.79, y, -0.05]);
      for (const z of [-0.155, 0.055]) {
        k.add(box(0.05, 0.42, 0.18), LAMP_YELLOW, [side * 1.805, y, z], [0, 0, 0], WINDOW_GLOW);
      }
      for (const z of [-0.42, 0.32]) k.add(box(0.04, 0.5, 0.17), '#3f5a52', [side * 1.8, y, z]);
    }
  }
  for (let i = 0; i < 24; i++) {
    k.add(box(0.152, 2.36, 0.06), RED, [-1.76 + i * 0.153, 1.4, -0.83], [0, 0, 0], { vary: 0.16 });
  }
  const gable = new Shape([
    new Vector2(-1.76, 0),
    new Vector2(1.76, 0),
    new Vector2(0, ROOF_RISE - 0.02),
  ]);
  k.add(new ExtrudeGeometry(gable, { depth: 0.05, bevelEnabled: false }), RED, [
    0,
    FLOORS[2],
    -0.86,
  ]);

  // The wall between left and right, and the white frame around the open front.
  k.add(box(0.05, 2.3, 1.5), TRIM, [0, 1.38, -0.04]);
  for (const x of [-1.76, 0, 1.76]) k.add(box(x ? 0.12 : 0.08, 2.34, 0.08), TRIM, [x, 1.4, 0.8]);
  for (const y of FLOORS) k.add(box(3.7, 0.1, 0.08), TRIM, [0, y - 0.045, 0.81]);
}

function backWindows(k: Kit) {
  for (const x of [-0.86, 0.86]) {
    for (const y of [0.8, 1.96]) {
      k.add(box(0.62, 0.6, 0.04), TRIM, [x, y, -0.87]);
      for (const half of [-0.135, 0.135]) {
        k.add(box(0.22, 0.46, 0.04), LAMP_YELLOW, [x + half, y, -0.885], [0, 0, 0], WINDOW_GLOW);
      }
    }
  }
  const y = FLOORS[2] + 0.5;
  k.add(tube(0.27, 0.27, 0.05, 28), TRIM, [0, y, -0.87], [QUARTER, 0, 0]);
  k.add(tube(0.21, 0.21, 0.05, 28), LAMP_YELLOW, [0, y, -0.885], [QUARTER, 0, 0], WINDOW_GLOW);
}

function roof(k: Kit) {
  const rows = 9;
  const tiles = 14;
  const row = ROOF_LENGTH / rows;
  for (const side of [-1, 1]) {
    const tilt = -side * ROOF_TILT;
    k.add(
      box(ROOF_LENGTH, 0.05, 2.02),
      '#5b4334',
      [...onRoof(side, ROOF_LENGTH / 2, 0), 0],
      [0, 0, tilt],
    );
    // The ceiling of the attic, seen from inside. It gets 0.34 when Study has a lamp.
    k.add(
      box(ROOF_LENGTH - 0.04, 0.012, 1.9),
      '#d9a878',
      [...onRoof(side, ROOF_LENGTH / 2, -0.034), 0],
      [0, 0, tilt],
      { lit: 0.06 },
    );
    for (let i = 0; i < rows; i++) {
      for (let j = 0; j < tiles; j++) {
        k.add(
          box(row * 1.2, 0.03, 0.139),
          SLATE,
          [...onRoof(side, (i + 0.5) * row + 0.02, 0.05), -0.94 + j * 0.1446 + (i % 2) * 0.012],
          [0, 0, -side * (ROOF_TILT - 0.09)],
          { vary: 0.34 },
        );
      }
    }
    for (const z of [1.02, -1.02]) {
      k.add(
        box(ROOF_LENGTH + 0.02, 0.15, 0.05),
        TRIM,
        [...onRoof(side, ROOF_LENGTH / 2, -0.03), z],
        [0, 0, tilt],
      );
    }
  }
  k.add(tube(0.06, 0.06, 2.06, 10), SLATE, [0, ROOF_TOP + 0.07, 0], [QUARTER, 0, 0]);
}

function chimney(k: Kit) {
  for (let row = 0; row < 8; row++) {
    for (const x of [0.84, 1.02]) {
      k.add(
        box(0.17, 0.095, 0.36),
        '#a4604a',
        [x, ROOF_TOP - 0.62 + row * 0.105, -0.3],
        [0, 0, 0],
        { vary: 0.35 },
      );
    }
  }
  k.add(box(0.46, 0.06, 0.46), '#6f5148', [0.93, ROOF_TOP + 0.24, -0.3]);
  k.add(tube(0.09, 0.11, 0.16, 14), '#9a5140', [0.93, ROOF_TOP + 0.34, -0.3]);
}

function outside(k: Kit) {
  // Lantern
  const [x, z] = [2.3, 0.62];
  k.add(tube(0.03, 0.04, 1.25, 10), METAL, [x, 0.62, z]);
  k.add(box(0.2, 0.26, 0.2), '#ffe0a0', [x, 1.36, z], [0, 0, 0], { lit: 2.6 });
  for (const dx of [-0.1, 0.1]) {
    for (const dz of [-0.1, 0.1]) k.add(box(0.02, 0.28, 0.02), METAL, [x + dx, 1.36, z + dz]);
  }
  k.add(new ConeGeometry(0.19, 0.14, 4), METAL, [x, 1.56, z], [0, Math.PI / 4, 0]);

  for (const pine of PINES) {
    const h = pine.height;
    k.add(tube(0.05, 0.07, h * 0.24, 8), '#5a4232', [pine.x, h * 0.1, pine.z]);
    for (let i = 0; i < 5; i++) {
      const t = i / 4;
      k.add(
        new ConeGeometry(h * (0.25 - 0.17 * t), h * (0.32 - 0.06 * t), 14),
        pine.colour,
        [pine.x, h * (0.3 + 0.57 * t), pine.z],
        [0, i, 0],
        { vary: 0.18 },
      );
    }
  }

  // Letter box
  k.add(tube(0.03, 0.03, 0.62, 8), WOOD, [-2.2, 0.3, 1.0]);
  k.add(softBox(0.36, 0.24, 0.22, 0.05), '#c8473a', [-2.2, 0.68, 1.0], [0, 0.5, 0]);
  k.add(box(0.03, 0.16, 0.05), TRIM, [-2.02, 0.78, 0.9], [0, 0.5, 0]);
}

/** Floor boards, walls and skirting: the same for the four rooms below the attic. */
export function roomBox(k: Kit, wall: string, floor = '#b98352') {
  const { width: w, height: h, depth: d } = ROOM;
  const skirting = '#f8ead2';
  for (let i = 0; i < 10; i++) {
    k.add(
      sheet(w / 10 - 0.006, d, 2, 8),
      floor,
      [-w / 2 + ((i + 0.5) * w) / 10, 0.004, 0],
      [-QUARTER, 0, 0],
      { vary: 0.24 },
    );
  }
  k.add(box(w, 0.03, d), '#7a5134', [0, -0.012, 0]);
  k.add(sheet(w, h, 16, 12), wall, [0, h / 2, -d / 2 + 0.012]);
  k.add(box(w, h, 0.02), TRIM, [0, h / 2, -d / 2]);
  for (const side of [-1, 1]) {
    const facing = [0, -side * QUARTER, 0] as const;
    k.add(sheet(d, h, 14, 12), wall, [side * (w / 2 - 0.012), h / 2, 0], facing);
    k.add(box(0.02, h, d), TRIM, [(side * w) / 2, h / 2, 0]);
    k.add(sheet(d, 0.34, 14, 4), skirting, [side * (w / 2 - 0.02), 0.17, 0], facing);
    k.add(box(0.03, 0.03, d), TRIM, [side * (w / 2 - 0.02), 0.35, 0]);
  }
  k.add(sheet(w, 0.34, 16, 4), skirting, [0, 0.17, -d / 2 + 0.02]);
  k.add(box(w, 0.03, 0.03), TRIM, [0, 0.35, -d / 2 + 0.025]);
}

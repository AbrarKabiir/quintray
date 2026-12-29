import { BufferAttribute, BufferGeometry, TorusGeometry } from 'three';
import { ball, box, Kit, softBox, type Triple, tube } from '../kit';
import { BACK, INK, PAPER, QUARTER, WOOD } from '../measures';
import { roomBox } from '../shell';
import { hangingLamp, lampOf } from './furniture';

/** The post room. The dial has no number yet, because there is no parcel of yours on the scale. */
export function shareRoom(): BufferGeometry {
  const k = new Kit(41);
  roomBox(k, '#3fae95');
  pigeonholes(k);
  k.add(box(1.0, 0.32, 0.36), WOOD, [0.28, 0.16, BACK + 0.2]);
  postBox(k);
  for (const [x, y, z, w, h, turn] of [
    [0.66, 0.11, 0.1, 0.27, 0.22, 0.15],
    [0.67, 0.28, 0.09, 0.19, 0.13, -0.15],
  ] as const) {
    k.add(softBox(w, h, w * 0.9, 0.01), '#c99a63', [x, y, z], [0, turn, 0], { vary: 0.2 });
    k.add(box(w * 1.01, 0.02, w * 0.92), '#f7ecd8', [x, y + h * 0.1, z], [0, turn, 0]);
  }
  scale(k);
  parcel(k, 0.5);
  plane(k, [0.36, 0.86, 0.42]);
  hangingLamp(k, -0.3, 0.96, 0.1);
  return k.build(lampOf(-0.05, 0.9, 0.45));
}

function pigeonholes(k: Kit) {
  const R = k.random;
  k.add(box(0.92, 0.66, 0.2), '#f7ecd8', [0.3, 0.66, BACK + 0.12]);
  for (let a = 0; a < 4; a++) {
    for (let b = 0; b < 3; b++) {
      const [x, y] = [-0.02 + a * 0.213, 0.45 + b * 0.21];
      k.add(box(0.185, 0.18, 0.02), '#5a4232', [x, y, BACK + 0.222]);
      if ((a * 3 + b) % 4 === 0) continue;
      const letters = 2 + ((a + b) % 3);
      for (let i = 0; i < letters; i++) {
        const lean = [0, 0, (R() - 0.5) * 0.3] as const;
        const at = [x + i * 0.008, y - 0.03 + i * 0.014] as const;
        const colour = [PAPER, '#ffd9a8', '#cfe2f7'][i % 3] ?? PAPER;
        k.add(box(0.15, 0.1, 0.006), colour, [...at, BACK + 0.24 + i * 0.007], lean);
        if (i === letters - 1) {
          const stamp = [at[0] + 0.045, at[1] + 0.024, BACK + 0.246 + i * 0.007] as const;
          k.add(box(0.03, 0.034, 0.004), '#c8413a', stamp, lean);
        }
      }
    }
  }
}

function postBox(k: Kit) {
  const [x, z] = [-0.58, BACK + 0.26];
  k.add(tube(0.17, 0.17, 0.62, 24), '#d1382c', [x, 0.35, z]);
  k.add(tube(0.19, 0.19, 0.05, 24), '#8f2c24', [x, 0.03, z]);
  k.add(ball(0.18, 20), '#d1382c', [x, 0.66, z], [0, 0, 0], { size: [1, 0.55, 1] });
  k.add(box(0.21, 0.035, 0.04), '#1c1210', [x, 0.57, BACK + 0.425]);
  k.add(box(0.16, 0.13, 0.012), PAPER, [x, 0.42, BACK + 0.432]);
  k.add(box(0.17, 0.11, 0.008), PAPER, [x + 0.02, 0.6, BACK + 0.44], [0.5, 0, 0.12], { lit: 0.8 });
}

function scale(k: Kit) {
  k.add(softBox(0.98, 0.09, 0.5, 0.03), '#39435a', [-0.13, 0.055, 0.3]);
  k.add(softBox(0.62, 0.035, 0.46, 0.015), '#c9d2dc', [-0.29, 0.125, 0.3]);
  k.add(tube(0.035, 0.045, 0.32, 14), '#4d586b', [0.22, 0.24, 0.26]);
  const [x, y] = [0.22, 0.56];
  const round = [QUARTER, 0, 0] as const;
  k.add(tube(0.235, 0.235, 0.09, 40), '#d9a441', [x, y, 0.26], round);
  k.add(tube(0.215, 0.215, 0.006, 40), PAPER, [x, y, 0.306], round);
  // The arc of the dial, open at the bottom.
  const arc = new TorusGeometry(0.17, 0.018, 4, 40, Math.PI * 1.4);
  k.add(arc, '#eadfc8', [x, y, 0.306], [0, 0, -Math.PI * 0.2], { size: [1, 1, 0.3] });
  k.add(box(0.022, 0.17, 0.012), '#c8413a', [x - 0.046, y + 0.034, 0.318], [0, 0, 0.94]);
  k.add(tube(0.026, 0.026, 0.02, 16), INK, [x, y, 0.318], round);
}

function parcel(k: Kit, size: number) {
  const s = size * 0.8;
  const [x, y, z] = [-0.3, 0.142, 0.3];
  const turn = 0.4;
  const [c, n] = [Math.cos(turn), Math.sin(turn)];
  const facing = [0, turn, 0] as const;
  const middle = [x, y + s / 2, z] as const;
  k.add(softBox(s, s, s, 0.02), '#d9b48a', middle, facing);
  k.add(softBox(s * 1.012, s * 1.012, s * 0.17, 0.01), '#c8413a', middle, facing);
  k.add(softBox(s * 0.17, s * 1.012, s * 1.012, 0.01), '#c8413a', middle, facing);
  for (const side of [-1, 1]) {
    const a = side * 0.14 * s;
    k.add(
      new TorusGeometry(0.14 * s, 0.05 * s, 8, 22),
      '#c8413a',
      [x + a * c, y + 1.09 * s, z - a * n],
      [0.5, turn + side * 0.5, 0],
    );
  }
}

function plane(k: Kit, at: Triple) {
  const fold = (points: number[], colour: string) => {
    const g = new BufferGeometry();
    g.setAttribute('position', new BufferAttribute(new Float32Array(points), 3));
    g.setAttribute('uv', new BufferAttribute(new Float32Array((points.length / 3) * 2), 2));
    g.computeVertexNormals();
    k.add(g, colour, at, [0.35, -0.5, 0.24], { lit: 0.95 });
  };
  const nose = [0.2, 0, 0];
  const left = [-0.15, 0.035, -0.14];
  const right = [-0.15, 0.035, 0.14];
  const tail = [-0.13, 0, 0];
  const keel = [-0.13, -0.07, 0];
  // Every fold is seen from both sides, so each triangle is there twice.
  fold([...nose, ...left, ...tail, ...nose, ...tail, ...left], '#ffffff');
  fold([...nose, ...tail, ...right, ...nose, ...right, ...tail], '#f3f6ff');
  fold([...nose, ...keel, ...tail, ...nose, ...tail, ...keel], '#c9d6ee');
}

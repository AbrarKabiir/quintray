import {
  type BufferAttribute,
  type BufferGeometry,
  CapsuleGeometry,
  ConeGeometry,
  PlaneGeometry,
  TorusGeometry,
} from 'three';
import { ball, box, Kit, type Triple, tube } from './kit';
import { INK, METAL, onRoof, PAPER, PINES, QUARTER, ROOF_LENGTH, ROOF_TOP, WOOD } from './measures';

const SNOW = '#f5f8ff';
const LEAVES = ['#4f8f3c', '#6aa84a', '#3f7a38', '#86b955'];
const BLOOMS = ['#ff7d6b', '#ffd45c', '#ffffff', '#f59ac0', '#c48bf0'];
const pick = (list: readonly string[], i: number) =>
  list[Math.abs(Math.trunc(i)) % list.length] ?? SNOW;

/** The height of the ground at a point, so grass stands on it. */
const hill = (x: number, z: number) =>
  0.04 * Math.sin(x * 1.3 + 0.5) * Math.cos(z * 1.7) + 0.015 * Math.sin(x * 4.1 + z * 3.3) - 0.02;

export function ground(): BufferGeometry {
  const g = new PlaneGeometry(14, 9.5, 72, 52);
  g.rotateX(-QUARTER);
  const p = g.getAttribute('position');
  for (let i = 0; i < p.count; i++) p.setY(i, hill(p.getX(i), p.getZ(i)));
  g.computeVertexNormals();
  return g;
}

/** Makes a smooth shape a little uneven, as snow and leaves are. */
function lumpy(g: BufferGeometry, amount: number, often: number): BufferGeometry {
  const p = g.getAttribute('position');
  for (let i = 0; i < p.count; i++) {
    const [x, y, z] = [p.getX(i), p.getY(i), p.getZ(i)];
    const n =
      1 +
      amount *
        (Math.sin(x * often + 1.3) * Math.cos(z * often * 1.1 + 0.4) +
          0.5 * Math.sin(y * often * 1.7 + z * often * 1.3));
    p.setXYZ(i, x * n, y * n, z * n);
  }
  g.computeVertexNormals();
  return g;
}

/** Turns every triangle over, so its front faces the other way. */
function flip(g: BufferGeometry) {
  const order = g.index;
  if (!order) return;
  const list = Array.from(order.array);
  for (let i = 0; i < list.length; i += 3) {
    const [a, b] = [list[i] ?? 0, list[i + 1] ?? 0];
    list[i] = b;
    list[i + 1] = a;
  }
  g.setIndex(list);
}

export function winter(): BufferGeometry {
  const k = new Kit(11);
  for (const side of [-1, 1]) {
    k.add(snowOnRoof(side), SNOW);
    for (let i = 0; i < 9; i++) {
      const [x, y] = onRoof(side, ROOF_LENGTH + 0.02, -0.06);
      const long = 0.07 + k.random() * 0.12;
      const z = -0.9 + i * 0.22 + k.random() * 0.06;
      k.add(new ConeGeometry(0.018, long, 6), '#dcebff', [x, y - long / 2, z], [Math.PI, 0, 0]);
    }
    for (const y of [0.78, 1.94]) {
      k.add(lumpy(ball(0.5, 14), 0.1, 9), SNOW, [side * 1.86, y - 0.25, -0.05], [0, 0, 0], {
        size: [0.1, 0.08, 0.58],
      });
    }
  }
  k.add(
    lumpy(new CapsuleGeometry(0.12, 1.9, 6, 18), 0.03, 6),
    SNOW,
    [0, ROOF_TOP + 0.09, 0],
    [QUARTER, 0, 0],
  );
  k.add(lumpy(ball(0.3), 0.08, 8), SNOW, [0.93, ROOF_TOP + 0.29, -0.3], [0, 0, 0], {
    size: [0.9, 0.28, 0.9],
  });
  for (const { x, z, height: h } of PINES) {
    for (let i = 0; i < 5; i++) {
      const t = i / 4;
      const cone = new ConeGeometry(h * (0.25 - 0.17 * t) * 0.86, h * (0.32 - 0.06 * t) * 0.72, 14);
      k.add(cone, SNOW, [x, h * (0.352 + 0.57 * t), z], [0, i, 0]);
    }
  }
  k.add(ball(0.2, 12), SNOW, [-2.2, 0.8, 1.0], [0, 0.5, 0], { size: [1, 0.3, 0.65] });
  k.add(ball(0.16, 12), SNOW, [2.3, 1.62, 0.62], [0, 0, 0], { size: [1, 0.35, 1] });

  const drifts: Triple[] = [
    [-1.95, 0.75, 0.42],
    [1.95, 0.95, 0.36],
    [-1.2, 1.35, 0.26],
    [1.3, 1.5, 0.22],
    [2.75, 0.3, 0.4],
    [-2.9, 0.75, 0.34],
  ];
  for (const [x, z, r] of drifts) {
    k.add(lumpy(ball(r), 0.12, 5), SNOW, [x, 0, z], [0, 0, 0], { size: [1.3, 0.42, 0.9] });
  }
  snowman(k, -2.75, 1.05);
  return k.build();
}

function snowOnRoof(side: number): BufferGeometry {
  const g = new PlaneGeometry(1, 1, 22, 26);
  const p = g.getAttribute('position');
  for (let i = 0; i < p.count; i++) {
    const u = p.getX(i) + 0.5;
    const v = p.getY(i) + 0.5;
    const wave = 0.07 * Math.sin(v * 15 + side) + 0.045 * Math.sin(v * 31 + side * 2);
    // Full in the middle, thin where it hangs over an edge.
    const full =
      Math.max(0, 1 - u ** 9) ** 0.45 * Math.max(0, 1 - Math.abs(2 * v - 1) ** 12) ** 0.45;
    const bumps = 1 + 0.2 * Math.sin(u * 7 + v * 9) + 0.13 * Math.sin(v * 21);
    const thick = 0.085 + 0.13 * full * bumps - 0.05 * (1 - full);
    const [x, y] = onRoof(side, u * (ROOF_LENGTH + 0.05 + wave * u), thick);
    p.setXYZ(i, x, y, (v - 0.5) * 2.14);
  }
  if (side > 0) flip(g);
  g.computeVertexNormals();
  const n = g.getAttribute('normal') as BufferAttribute;
  let up = 0;
  for (let i = 0; i < n.count; i++) up += n.getY(i);
  if (up < 0) {
    flip(g);
    g.computeVertexNormals();
  }
  return g;
}

function snowman(k: Kit, x: number, z: number) {
  const red = '#c8473a';
  k.add(lumpy(ball(0.27, 18), 0.03, 7), SNOW, [x, 0.22, z]);
  k.add(ball(0.19), SNOW, [x, 0.58, z]);
  k.add(ball(0.135), SNOW, [x, 0.84, z]);
  k.add(
    new ConeGeometry(0.026, 0.16, 8),
    '#f08a3c',
    [x + 0.05, 0.84, z + 0.18],
    [QUARTER, 0, -0.25],
  );
  for (const eye of [-0.025, 0.08]) k.add(ball(0.016, 8), INK, [x + eye, 0.89, z + 0.12]);
  for (const y of [0.5, 0.58, 0.66]) k.add(ball(0.016, 8), INK, [x + 0.03, y, z + 0.185]);
  k.add(new TorusGeometry(0.125, 0.036, 8, 22), red, [x, 0.72, z], [QUARTER, 0, 0]);
  k.add(box(0.07, 0.2, 0.03), red, [x + 0.1, 0.62, z + 0.15], [-0.1, 0.3, 0.15]);
  for (const side of [-1, 1]) {
    k.add(tube(0.012, 0.012, 0.32, 6), '#5a4232', [x + side * 0.27, 0.66, z], [0, 0, -side]);
  }
  k.add(tube(0.1, 0.1, 0.13, 18), METAL, [x, 1.02, z], [0, 0, 0.08]);
  k.add(tube(0.16, 0.16, 0.016, 20), METAL, [x, 0.955, z], [0, 0, 0.08]);
}

export function summer(): BufferGeometry {
  const k = new Kit(17);
  bush(k, -1.98, 0.72, 0.36, 12);
  bush(k, 2.0, 0.98, 0.32, 12);
  bush(k, 1.98, -0.1, 0.34, 6);
  bush(k, -2.0, -0.2, 0.34, 6);
  bush(k, 2.72, 0.15, 0.3, 8);
  bush(k, -0.95, 1.02, 0.14, 7);
  bush(k, 0.98, 1.04, 0.15, 7);
  flowerBoxes(k);
  ivy(k);
  meadow(k);
  deckChair(k, -2.78, 0.98, 0.5);
  for (const [x, z, h] of [
    [2.62, 0.62, 1.0],
    [2.86, 0.5, 0.8],
    [2.45, 0.42, 0.72],
  ] as const) {
    k.add(tube(0.014, 0.018, h, 6), pick(LEAVES, 0), [x, h / 2, z]);
    k.add(tube(0.12, 0.12, 0.02, 14), '#ffc93c', [x, h, z + 0.03], [1.25, 0, 0]);
    k.add(tube(0.06, 0.06, 0.035, 12), '#6b4630', [x, h + 0.005, z + 0.04], [1.25, 0, 0]);
  }
  return k.build();
}

function bush(k: Kit, x: number, z: number, r: number, flowers: number) {
  const R = k.random;
  for (let i = 0; i < 5; i++) {
    k.add(
      lumpy(ball(r * (0.6 + R() * 0.4), 12), 0.13, 11),
      pick(LEAVES, i),
      [x + (R() - 0.5) * r * 1.5, r * 0.42 + R() * r * 0.3, z + (R() - 0.5) * r],
      [0, i, 0],
      { vary: 0.2 },
    );
  }
  for (let i = 0; i < flowers; i++) {
    const around = R() * 6.3;
    const up = R() * 0.9 + 0.3;
    k.add(ball(0.034, 7), pick(BLOOMS, x > 0 ? i : i + 2), [
      x + Math.cos(around) * r * 1.05 * Math.sin(up),
      r * 0.5 + Math.cos(up) * r * 0.75,
      z + Math.abs(Math.sin(around)) * r * 0.95 * Math.sin(up) + 0.06,
    ]);
  }
}

function flowerBoxes(k: Kit) {
  const R = k.random;
  for (const side of [-1, 1]) {
    for (const y of [0.78, 1.94]) {
      k.add(box(0.13, 0.1, 0.56), WOOD, [side * 1.87, y - 0.33, -0.05]);
      for (let i = 0; i < 9; i++) {
        const colour = i % 3 ? pick(LEAVES, i) : pick(BLOOMS, i / 3 + (side > 0 ? 1 : 0));
        const at: Triple = [side * (1.87 + R() * 0.04), y - 0.26 + R() * 0.05, -0.29 + i * 0.06];
        k.add(ball(0.05, 7), colour, at);
      }
    }
  }
}

/** Ivy climbs the left corner and then follows the edge of the roof. */
function ivy(k: Kit) {
  const R = k.random;
  for (let i = 0; i < 110; i++) {
    const t = i / 110;
    const onWall = t < 0.62;
    const [x, y] = onWall
      ? [-1.76 + Math.sin(t * 17) * 0.05, 0.2 + t * 3.6]
      : onRoof(-1, ROOF_LENGTH - (t - 0.62) * 3.6, -0.03);
    k.add(
      ball(0.055 + R() * 0.03, 6),
      pick(LEAVES, i),
      [x + (R() - 0.5) * 0.13, y + (R() - 0.5) * 0.1, (onWall ? 0.86 : 1.05) + R() * 0.05],
      [R(), R(), R()],
      { size: [1, 0.75, 0.5], vary: 0.25 },
    );
    if (i % 13 === 5) {
      k.add(ball(0.034, 7), pick(BLOOMS, i), [x + (i % 2 ? 0.05 : -0.05), y, onWall ? 0.93 : 1.12]);
    }
  }
}

function meadow(k: Kit) {
  const R = k.random;
  for (let i = 0; i < 150; i++) {
    const around = R() * 6.3;
    const far = 2.3 + R() * 1.5;
    const x = Math.cos(around) * far * 1.05;
    const z = Math.sin(around) * far * 0.62 + 0.3;
    if (Math.abs(x) < 1.95 && z < 1) continue; // the house stands here
    const h = 0.07 + R() * 0.1;
    for (const lean of [-0.2, 0.25]) {
      k.add(
        new ConeGeometry(0.012, h, 4),
        pick(LEAVES, i),
        [x, hill(x, z) + h / 2, z],
        [lean * 0.6, 0, lean],
      );
    }
    if (i % 3 === 0) k.add(ball(0.028, 7), pick(BLOOMS, i), [x, hill(x, z) + h + 0.02, z]);
  }
}

function deckChair(k: Kit, x: number, z: number, turn: number) {
  const [c, s] = [Math.cos(turn), Math.sin(turn)];
  const at = (a: number, y: number, b: number): Triple => [x + a * c + b * s, y, z - a * s + b * c];
  for (let i = 0; i < 7; i++) {
    const colour = i % 2 ? PAPER : '#ef7c55';
    k.add(box(0.058, 0.02, 0.72), colour, at(-0.174 + i * 0.058, 0.36, -0.02), [0.52, turn, 0]);
  }
  for (const a of [-0.22, 0.22]) {
    k.add(box(0.03, 0.03, 0.86), '#c99a63', at(a, 0.34, -0.02), [0.52, turn, 0]);
    k.add(box(0.03, 0.03, 0.66), '#c99a63', at(a, 0.2, 0.04), [-0.62, turn, 0]);
  }
}

import {
  BoxGeometry,
  BufferAttribute,
  type BufferGeometry,
  Color,
  CylinderGeometry,
  Euler,
  Matrix4,
  PlaneGeometry,
  Quaternion,
  SphereGeometry,
  Vector3,
} from 'three';
import { RoundedBoxGeometry } from 'three/addons/geometries/RoundedBoxGeometry.js';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

export type Triple = readonly [number, number, number];

export const box = (w: number, h: number, d: number) => new BoxGeometry(w, h, d);
export const softBox = (w: number, h: number, d: number, r = 0.02) =>
  new RoundedBoxGeometry(w, h, d, r < 0.03 ? 1 : 2, r);
export const tube = (top: number, bottom: number, h: number, sides = 20) =>
  new CylinderGeometry(top, bottom, h, sides);
export const ball = (r: number, sides = 16) => new SphereGeometry(r, sides, Math.ceil(sides * 0.7));
export const sheet = (w: number, h: number, across = 10, up = 8) =>
  new PlaneGeometry(w, h, across, up);

/** The same numbers every time, so the house looks the same every time. */
export function seeded(seed: number): () => number {
  let n = seed;
  return () => {
    n = (n * 16807) % 2147483647;
    return n / 2147483647;
  };
}

export interface Finish {
  /** How strongly lamplight colours this shape. Left out, it is worked out from the lamp. */
  lit?: number;
  /** How much each copy's brightness may differ, so a row of boards does not look printed. */
  vary?: number;
  size?: Triple;
}

/** Where a room's lamp hangs, and the walls that make its corners darker. */
export interface Lamp {
  at: Triple;
  halfWidth: number;
  halfDepth: number;
}

/**
 * Coloured shapes go in, one mesh comes out. A mesh is one draw call however many shapes it holds,
 * so everything in a room that never moves on its own is built with one kit.
 */
export class Kit {
  readonly random: () => number;
  private readonly shapes: BufferGeometry[] = [];

  constructor(seed: number) {
    this.random = seeded(seed);
  }

  add(
    shape: BufferGeometry,
    colour: string,
    at: Triple = [0, 0, 0],
    turn: Triple = [0, 0, 0],
    { lit = -1, vary = 0, size }: Finish = {},
  ): this {
    const g = shape.index ? shape.toNonIndexed() : shape;
    if (size) g.scale(...size);
    const rotation = new Quaternion().setFromEuler(new Euler(...turn));
    g.applyMatrix4(new Matrix4().compose(new Vector3(...at), rotation, new Vector3(1, 1, 1)));
    g.deleteAttribute('uv');

    const corners = g.getAttribute('position').count;
    const { r, g: green, b } = new Color(colour);
    const shade = 1 + (this.random() - 0.5) * vary;
    const colours = new Float32Array(corners * 3);
    for (let i = 0; i < corners; i++) {
      colours.set([r * shade, green * shade, b * shade], i * 3);
    }
    g.setAttribute('color', new BufferAttribute(colours, 3));
    g.setAttribute('lamp', new BufferAttribute(new Float32Array(corners).fill(lit), 1));
    this.shapes.push(g);
    return this;
  }

  /** Joins the shapes. With a lamp, its light is worked out here once and stored per corner. */
  build(lamp?: Lamp): BufferGeometry {
    const whole = mergeGeometries(this.shapes);
    const light = whole.getAttribute('lamp');
    const place = whole.getAttribute('position');
    const normal = whole.getAttribute('normal');
    const p = new Vector3();
    const n = new Vector3();
    for (let i = 0; i < light.count; i++) {
      if (light.getX(i) >= 0) continue;
      p.fromBufferAttribute(place, i);
      n.fromBufferAttribute(normal, i);
      light.setX(i, lamp ? lamplight(p, n, lamp) : 0);
    }
    return whole;
  }
}

function lamplight(p: Vector3, n: Vector3, lamp: Lamp): number {
  const dx = lamp.at[0] - p.x;
  const dy = lamp.at[1] - p.y;
  const dz = lamp.at[2] - p.z;
  const far2 = dx * dx + dy * dy + dz * dz;
  const facing = Math.max(0, (n.x * dx + n.y * dy + n.z * dz) / Math.sqrt(far2));
  let light = 0.2 + (0.92 * (0.25 + 0.75 * facing)) / (0.45 + far2 * 1.15);
  // Corners between the floor and the walls get less light.
  if (n.y < 0.5) light *= 1 - 0.4 * Math.exp(-p.y / 0.09);
  if (Math.abs(n.x) < 0.5) light *= 1 - 0.32 * Math.exp(-(lamp.halfWidth - Math.abs(p.x)) / 0.1);
  if (n.z < 0.5) light *= 1 - 0.3 * Math.exp(-(p.z + lamp.halfDepth) / 0.1);
  return light;
}

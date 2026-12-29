import type { Triple } from './kit';
import type { Tool } from './seasons';

/** One room, inside. */
export const ROOM = { width: 1.64, height: 1.06, depth: 1.5 } as const;
/** The attic follows the roof, so it is wider. */
export const ATTIC_HALF_WIDTH = 1.5;
/** The wall behind the furniture. */
export const BACK = -ROOM.depth / 2;

export const FLOORS = [0.22, 1.38, 2.54] as const;
const SIDE = 0.86;

/** Where each room stands in the house. */
export const PLACES: Record<Tool, readonly [number, number]> = {
  convert: [-SIDE, FLOORS[0]],
  documents: [-SIDE, FLOORS[1]],
  share: [SIDE, FLOORS[0]],
  find: [SIDE, FLOORS[1]],
  study: [0, FLOORS[2]],
};

export const ROOF_RISE = 1.3;
export const ROOF_HALF = 1.78;
export const ROOF_TILT = Math.atan(ROOF_RISE / ROOF_HALF);
export const ROOF_LENGTH = (ROOF_HALF + 0.3) / Math.cos(ROOF_TILT);
export const ROOF_TOP = FLOORS[2] + ROOF_RISE;

export const CHIMNEY: Triple = [0.93, ROOF_TOP + 0.45, -0.3];

/** A point on the left (-1) or right (1) roof, `down` from the ridge and `out` from the tiles. */
export function onRoof(side: number, down: number, out: number): [number, number] {
  return [
    side * (Math.cos(ROOF_TILT) * down + Math.sin(ROOF_TILT) * out),
    ROOF_TOP - Math.sin(ROOF_TILT) * down + Math.cos(ROOF_TILT) * out,
  ];
}

export const PINES: readonly { x: number; z: number; height: number; colour: string }[] = [
  { x: -2.5, z: -0.75, height: 2.3, colour: '#2f5a4c' },
  { x: -3.05, z: -0.1, height: 1.45, colour: '#386654' },
  { x: 2.65, z: -0.85, height: 1.85, colour: '#2f5a4c' },
];

export const WOOD = '#8a5a38';
export const TRIM = '#fbf3e4';
export const RED = '#a33d32';
export const SLATE = '#46516e';
export const INK = '#1c2334';
export const METAL = '#2a3040';
export const PAPER = '#fffaf0';
export const LAMP_YELLOW = '#ffd98f';
export const QUARTER = Math.PI / 2;

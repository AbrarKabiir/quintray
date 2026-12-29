import { ConeGeometry } from 'three';
import { ball, box, type Kit, softBox, tube } from '../kit';
import { ROOM, WOOD } from '../measures';

/** Pieces that more than one room uses. */

export function shelf(k: Kit, x: number, y: number, z: number, width: number) {
  k.add(box(width, 0.025, 0.16), WOOD, [x, y, z]);
}

export function table(k: Kit, x: number, z: number, w: number, d: number, h: number) {
  k.add(softBox(w, 0.04, d, 0.015), WOOD, [x, h, z]);
  for (const a of [-1, 1]) {
    for (const b of [-1, 1]) {
      const at = [x + a * (w / 2 - 0.05), h / 2, z + b * (d / 2 - 0.05)] as const;
      k.add(box(0.035, h, 0.035), WOOD, at);
    }
  }
}

export function rug(k: Kit, x: number, z: number, r: number, outer: string, inner: string) {
  k.add(tube(r, r, 0.012, 40), outer, [x, 0.012, z]);
  k.add(tube(r * 0.72, r * 0.72, 0.014, 40), inner, [x, 0.014, z]);
  k.add(tube(r * 0.42, r * 0.42, 0.016, 40), outer, [x, 0.016, z]);
}

export function hangingLamp(k: Kit, x: number, y: number, z: number) {
  const top = ROOM.height;
  k.add(tube(0.008, 0.008, top - y, 6), '#3a3030', [x, (top + y) / 2, z]);
  const shade = new ConeGeometry(0.15, 0.12, 22, 1, true);
  k.add(shade, '#fbeed6', [x, y + 0.03, z], [0, 0, 0], { lit: 1.6 });
  k.add(ball(0.045, 12), '#fff3d0', [x, y - 0.03, z], [0, 0, 0], { lit: 5 });
}

/** The lamp and walls of a room, for `Kit.build`. */
export const lampOf = (x: number, y: number, z: number, halfWidth = ROOM.width / 2) => ({
  at: [x, y, z] as const,
  halfWidth,
  halfDepth: ROOM.depth / 2,
});

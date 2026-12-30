import type { Chimney } from '../scene/House';
import { seeded } from '../scene/random';
import type { Air } from '../scene/seasons';
import { makeSprites } from './sprites';

type Pen = CanvasRenderingContext2D;

/** Upper limits from DESIGN. Slow PCs get fewer. */
export const MOST: Record<Air, number> = { snow: 260, seeds: 64, fireflies: 54 };

interface Speck {
  /** Place on the window, both from 0 to 1. */
  x: number;
  y: number;
  radius: number;
  fall: number;
  phase: number;
  sway: number;
  opacity: number;
  /** In front of the house, or behind it. */
  near: boolean;
}

const random = seeded(5);

/** The last ten are large, soft and close to the viewer. The seventy after 190 are in front. */
const specks: Speck[] = Array.from({ length: MOST.snow }, (_, i) => {
  const large = i >= 250;
  const near = i >= 190;
  return {
    x: random(),
    y: random(),
    radius: large ? 9 + random() * 13 : near ? 1.6 + random() * 2.6 : 0.8 + random() * 1.5,
    fall: large
      ? 0.075 + random() * 0.03
      : near
        ? 0.05 + random() * 0.035
        : 0.02 + random() * 0.022,
    phase: random() * 7,
    sway: 0.4 + random() * 0.7,
    opacity: large ? 0.16 : near ? 0.85 : 0.35 + random() * 0.5,
    near,
  };
});

const puffs = Array.from({ length: 14 }, (_, i) => ({ age: i / 14, phase: random() * 7 }));

const butterflies = [
  { colour: '#ff9a5c', x: 0.3, y: 0.55, phase: 0 },
  { colour: '#fff3d6', x: 0.52, y: 0.3, phase: 2.3 },
  { colour: '#ffd45c', x: 0.18, y: 0.72, phase: 4.6 },
];

const LARGE = 8;

/** Paints one kind of air on two flat canvases, one behind the house and one in front of it. */
export class AirPainter {
  private readonly sprites = makeSprites();
  private clock = 0;
  /** A push from the pointer. It dies away by itself. */
  private wind = 0;
  /** Which share of the specks is drawn. */
  share = 1;
  /** Points of the canvas for each point of the window. Less than one on a very large window. */
  scale = 1;

  constructor(
    private readonly far: Pen,
    private readonly near: Pen,
  ) {}

  push(pixels: number): void {
    this.wind = Math.max(-0.16, Math.min(0.16, this.wind + pixels * 0.00035));
  }

  count(kind: Air): number {
    return Math.round(MOST[kind] * this.share);
  }

  paint(kind: Air, seconds: number, chimney: Chimney['at']): void {
    const w = this.far.canvas.width / this.scale;
    const h = this.far.canvas.height / this.scale;
    for (const pen of [this.far, this.near]) pen.setTransform(this.scale, 0, 0, this.scale, 0, 0);
    this.clock += seconds;
    this.wind *= 0.96;
    this.far.clearRect(0, 0, w, h);
    this.near.clearRect(0, 0, w, h);
    const flying = specks.slice(specks.length - this.count(kind));
    if (kind === 'snow') {
      this.snow(flying, seconds, w, h);
      if (chimney) this.smoke(seconds, chimney, w, h);
    } else if (kind === 'seeds') {
      this.seeds(flying, seconds, w, h);
      this.butterflies(w, h);
    } else {
      this.fireflies(flying, seconds, w, h);
    }
    this.far.globalAlpha = 1;
    this.near.globalAlpha = 1;
  }

  private stamp(pen: Pen, sprite: HTMLCanvasElement, x: number, y: number, size: number) {
    pen.drawImage(sprite, x - size / 2, y - size / 2, size, size);
  }

  private snow(flying: Speck[], d: number, w: number, h: number) {
    for (const f of flying) {
      const pen = f.near ? this.near : this.far;
      f.y += f.fall * d;
      const drift = Math.sin(this.clock * f.sway + f.phase) * 0.006 + 0.004;
      f.x += (drift + this.wind * (f.near ? 1 : 0.4)) * d;
      comeBack(f);
      pen.globalAlpha = f.opacity;
      const { mist, nearFlake, farFlake } = this.sprites;
      const sprite = f.radius > LARGE ? mist : f.near ? nearFlake : farFlake;
      this.stamp(pen, sprite, f.x * w, f.y * h, f.radius * 2.4);
    }
  }

  private smoke(d: number, chimney: { x: number; y: number }, w: number, h: number) {
    for (const puff of puffs) {
      puff.age = (puff.age + d * 0.075) % 1;
      const t = puff.age;
      const size = h * (0.018 + t * 0.11);
      this.far.globalAlpha = 0.34 * Math.sin(Math.min(1, t * 1.5 + 0.06) * Math.PI) * (1 - t * 0.5);
      const sway = Math.sin(puff.phase + t * 3 + this.clock * 0.25) * 0.008;
      const x = chimney.x * w + (t * t * 0.09 + sway) * h;
      this.stamp(this.far, this.sprites.mist, x, chimney.y * h - t * h * 0.24, size);
    }
  }

  private seeds(flying: Speck[], d: number, w: number, h: number) {
    for (const f of flying) {
      const pen = f.near ? this.near : this.far;
      f.y += (Math.sin(this.clock * f.sway * 0.7 + f.phase) * 0.018 - 0.004) * d;
      f.x += (0.016 + f.sway * 0.014 + this.wind * 1.2) * d;
      comeBack(f);
      if (f.radius > LARGE) {
        pen.globalAlpha = 0.13;
        this.stamp(pen, this.sprites.sunDust, f.x * w, f.y * h, f.radius * 4);
        continue;
      }
      pen.globalAlpha = 0.55 + f.sway * 0.4;
      pen.save();
      pen.translate(f.x * w, f.y * h);
      pen.rotate(Math.sin(this.clock * f.sway + f.phase) * 0.4 + 0.2);
      this.stamp(pen, this.sprites.seed, 0, 0, 9 + f.radius * 3.4);
      pen.restore();
    }
  }

  private butterflies(w: number, h: number) {
    const pen = this.near;
    const t = this.clock;
    pen.globalAlpha = 1;
    for (const { colour, x, y, phase } of butterflies) {
      const open = 0.25 + 0.75 * Math.abs(Math.sin(t * 7 + phase));
      pen.save();
      pen.translate(
        (x + Math.sin(t * 0.23 + phase) * 0.09 + Math.sin(t * 0.61 + phase) * 0.02) * w,
        (y + Math.sin(t * 0.37 + phase * 2) * 0.07 + Math.sin(t * 1.9 + phase) * 0.012) * h,
      );
      pen.rotate(Math.sin(t * 0.4 + phase) * 0.5);
      pen.fillStyle = colour;
      for (const side of [-1, 1]) {
        pen.beginPath();
        pen.ellipse(side * 5.4 * open, -3, 5.6 * open, 6, side * 0.5, 0, 7);
        pen.ellipse(side * 4 * open, 4, 3.8 * open, 4.2, side * -0.4, 0, 7);
        pen.fill();
      }
      pen.fillStyle = '#4a3426';
      pen.fillRect(-0.9, -6, 1.8, 12);
      pen.restore();
    }
  }

  private fireflies(flying: Speck[], d: number, w: number, h: number) {
    for (const f of flying) {
      const pen = f.near ? this.near : this.far;
      f.y += Math.sin(this.clock * f.sway + f.phase) * 0.016 * d;
      f.x += (Math.cos(this.clock * f.sway * 0.8 + f.phase * 2) * 0.014 + this.wind * 0.5) * d;
      comeBack(f);
      const glow = Math.max(0, Math.sin(this.clock * (0.9 + f.sway) + f.phase * 3));
      const size = (7 + Math.min(f.radius, 4) * 5) * (0.6 + glow * 0.5);
      pen.globalAlpha = 0.12 + 0.88 * glow * glow;
      this.stamp(pen, this.sprites.firefly, f.x * w, (0.42 + f.y * 0.55) * h, size);
    }
  }
}

/** Whatever leaves the window comes in again on the other side. */
function comeBack(f: Speck) {
  if (f.y > 1.04) {
    f.y = -0.04;
    f.x = random();
  } else if (f.y < -0.05) {
    f.y = 1.03;
  }
  if (f.x > 1.03) f.x = -0.03;
  else if (f.x < -0.03) f.x = 1.03;
}

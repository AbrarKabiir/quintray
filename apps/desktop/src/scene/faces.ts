import { CanvasTexture, SRGBColorSpace } from 'three';
import { INK } from './measures';

/** Words and pictures inside the scene. Each is drawn once, with the app's own fonts. */

type Pen = CanvasRenderingContext2D;
type Drawing = (g: Pen, width: number, height: number) => void;

const redraw = new Map<CanvasTexture, () => void>();

function drawn(width: number, height: number, draw: Drawing): CanvasTexture {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const texture = new CanvasTexture(canvas);
  texture.colorSpace = SRGBColorSpace;
  texture.anisotropy = 4;
  const again = () => {
    const g = canvas.getContext('2d');
    if (g) draw(g, width, height);
    texture.needsUpdate = true;
  };
  again();
  redraw.set(texture, again);
  return texture;
}

/** The first drawing may happen before the fonts are ready. */
export async function redrawWithFonts(): Promise<void> {
  await Promise.all([document.fonts.load('700 60px "Instrument Sans Variable"')]).catch(() => {});
  for (const again of redraw.values()) again();
}

function bar(g: Pen, x: number, y: number, w: number, h: number, colour: string) {
  g.fillStyle = colour;
  g.beginPath();
  g.roundRect(x, y, w, h, Math.min(w, h) / 2);
  g.fill();
}

function fill(g: Pen, colour: string, x: number, y: number, w: number, h: number) {
  g.fillStyle = colour;
  g.fillRect(x, y, w, h);
}

function shape(g: Pen, colour: string, points: readonly (readonly [number, number])[]) {
  g.fillStyle = colour;
  g.beginPath();
  for (const [x, y] of points) g.lineTo(x, y);
  g.fill();
}

const PICTURES = {
  photo: (g: Pen, w: number, h: number) => {
    fill(g, '#8fc9f2', 0, 0, w, h);
    g.fillStyle = '#ffe9a6';
    g.beginPath();
    g.arc(180, 64, 34, 0, 7);
    g.fill();
    shape(g, '#ffffff', [
      [20, 180],
      [98, 66],
      [176, 180],
    ]);
    shape(g, '#22688f', [
      [100, 180],
      [186, 104],
      [270, 180],
    ]);
    fill(g, '#3f8f5c', 0, 176, w, 80);
  },
  film: (g: Pen, w: number, h: number) => {
    fill(g, '#e8714a', 0, 0, w, h);
    fill(g, INK, 0, 0, w, 34);
    fill(g, INK, 0, 196, w, 40);
    for (let x = 12; x < w; x += 42) {
      fill(g, '#fff5e4', x, 9, 24, 16);
      fill(g, '#fff5e4', x, 206, 24, 16);
    }
    shape(g, '#fff5e4', [
      [94, 64],
      [94, 168],
      [182, 116],
    ]);
  },
  wave: (g: Pen, w: number, h: number) => {
    fill(g, '#f7c766', 0, 0, w, h);
    for (const [i, a] of [50, 110, 170, 90, 190, 130, 60, 110].entries()) {
      bar(g, 24 + i * 27, 116 - a / 2, 16, a, INK);
    }
  },
};

export type Kind = keyof typeof PICTURES;

const KINDS: Record<string, Kind> = {
  ...Object.fromEntries(
    ['HEIC', 'JPG', 'PNG', 'WEBP', 'AVIF', 'TIFF', 'BMP', 'GIF'].map((t) => [t, 'photo']),
  ),
  ...Object.fromEntries(['MP4', 'MKV', 'WEBM', 'MOV', 'AVI'].map((t) => [t, 'film'])),
  ...Object.fromEntries(['MP3', 'M4A', 'WAV', 'FLAC', 'OGG'].map((t) => [t, 'wave'])),
};

const cards = new Map<string, CanvasTexture>();

/** The face of a card on the belt: a small picture of its kind and its type in words. */
export function cardPicture(label: string, colour: string): CanvasTexture {
  const type = label.toUpperCase();
  const name = `${type} ${colour}`;
  let texture = cards.get(name);
  if (!texture) {
    texture = drawn(256, 320, (g, w, h) => {
      PICTURES[KINDS[type] ?? 'photo'](g, w, h);
      fill(g, colour, 0, 226, w, 94);
      g.fillStyle = '#ffffff';
      g.font = `700 ${type.length > 4 ? 60 : 74}px "Instrument Sans Variable", sans-serif`;
      g.textAlign = 'center';
      g.textBaseline = 'middle';
      g.fillText(type, w / 2, 276);
    });
    cards.set(name, texture);
  }
  return texture;
}

/** Two arrows that chase each other, on the front of the machine. */
export const arrowsPicture = () =>
  drawn(256, 256, (g, w, h) => {
    fill(g, '#ffb04d', 0, 0, w, h);
    g.strokeStyle = '#ffffff';
    g.lineWidth = 26;
    for (const from of [0.35, 0.35 + Math.PI]) {
      const to = from + 2.05;
      g.beginPath();
      g.arc(128, 128, 66, from, to);
      g.stroke();
      g.save();
      g.translate(128 + Math.cos(to) * 66, 128 + Math.sin(to) * 66);
      g.rotate(to + Math.PI / 2);
      shape(g, '#ffffff', [
        [-6, -36],
        [44, 0],
        [-6, 36],
      ]);
      g.restore();
    }
  });

/** The ground is round and fades out, so the picture of the valley goes on behind it. */
export const groundEdge = () => {
  const texture = drawn(256, 256, (g, w, h) => {
    const fade = g.createRadialGradient(128, 128, 20, 128, 128, 126);
    fade.addColorStop(0, '#ffffff');
    fade.addColorStop(0.5, '#c8c8c8');
    fade.addColorStop(1, '#000000');
    g.fillStyle = fade;
    g.fillRect(0, 0, w, h);
  });
  texture.colorSpace = '';
  return texture;
};

import { CanvasTexture, SRGBColorSpace } from 'three';
import { type LearnState, wrap } from './learn';
import { INK, PAPER } from './measures';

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
  const fonts = ['700 60px "Instrument Sans Variable"', '700 60px "Shippori Mincho"'];
  await Promise.all(fonts.map((font) => document.fonts.load(font))).catch(() => {});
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

const BANDS: Record<string, string> = {
  '': '#c5303a',
  ' ': '#2b5fb4',
  PDF: '#c5303a',
  DOCX: '#2b5fb4',
  XLSX: '#1f7a4d',
  PPTX: '#b9501d',
  SCAN: '#6b7280',
  TEXT: '#17633d',
};
const PICTURE_BAND = '#22688f';

/** The words, or as many letters of them as there is room for. */
function short(g: Pen, words: string, room: number): string {
  if (g.measureText(words).width <= room) return words;
  const letters = [...words];
  while (letters.length > 1 && g.measureText(`${letters.join('')}…`).width > room) letters.pop();
  return `${letters.join('')}…`;
}

/**
 * The face of a sheet in the office: what it is on a band, the name of the file and some lines.
 * Each sheet has a picture of its own, because names are endless and a store of them would grow.
 */
export function sheetPicture() {
  let [label, name] = ['', ''];
  const texture = drawn(264, 360, (g, w, h) => {
    fill(g, '#fff8ec', 0, 0, w, h);
    fill(g, BANDS[label] ?? PICTURE_BAND, 0, 0, w, 116);
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    g.fillStyle = '#ffffff';
    g.font = '700 78px "Instrument Sans Variable", sans-serif';
    g.fillText(label.trim(), w / 2, 62);
    if (name) {
      g.fillStyle = INK;
      g.font = '700 38px "Instrument Sans Variable", sans-serif';
      g.fillText(short(g, name, w - 28), w / 2, 156);
    }
    for (let i = name ? 2 : 0; i < 7; i++) {
      bar(g, 24, 142 + i * 30, i === 6 ? 120 : 214 - (i % 2) * 24, 10, '#a79f94');
    }
  });
  return {
    texture,
    show: (nowLabel: string, nowName: string) => {
      if (label === nowLabel && name === nowName) return;
      [label, name] = [nowLabel, nowName];
      redraw.get(texture)?.();
    },
    dispose: () => forget(texture),
  };
}

/** The face of the scale: how far the limit is in green, its mark in red, and a number. */
export function dialPicture() {
  let [number, unit] = ['', ''];
  let mark: number | null = null;
  const angle = (at: number) => Math.PI * (0.8 + at * 1.4);
  const texture = drawn(256, 256, (g, w, h) => {
    fill(g, PAPER, 0, 0, w, h);
    const arc = (from: number, to: number, colour: string) => {
      g.strokeStyle = colour;
      g.beginPath();
      g.arc(128, 128, 100, from, to);
      g.stroke();
    };
    g.lineWidth = 24;
    arc(angle(0), angle(1), '#eadfc8');
    if (mark !== null) {
      arc(angle(0), angle(mark), '#2f9e5f');
      arc(angle(mark) - 0.02, angle(mark) + 0.07, '#c8413a');
    }
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    g.fillStyle = INK;
    // Four digits have to fit between the ends of the arc.
    g.font = `700 ${number.length > 3 ? 46 : 60}px "Instrument Sans Variable", sans-serif`;
    g.fillText(number, 128, 188);
    g.fillStyle = '#5b5a5e';
    g.font = '700 32px "Instrument Sans Variable", sans-serif';
    g.fillText(unit, 128, 229);
  });
  return {
    texture,
    show: (nowNumber: string, nowUnit: string, nowMark: number | null) => {
      if (number === nowNumber && unit === nowUnit && mark === nowMark) return;
      [number, unit, mark] = [nowNumber, nowUnit, nowMark];
      redraw.get(texture)?.();
    },
    dispose: () => forget(texture),
  };
}

/** How much of the open book is seen through the glass, across and up. */
const THROUGH = [0.27, 0.43] as const;

/** The open pages with their lines. A word that was found is marked on them. */
export function bookPicture() {
  let word = '';
  let at: readonly [number, number] = [0.5, 0.5];
  const texture = drawn(640, 400, (g, w, h) => {
    fill(g, PAPER, 0, 0, w, h);
    const fold = g.createLinearGradient(270, 0, 370, 0);
    fold.addColorStop(0, 'rgb(120 90 50 / 0)');
    fold.addColorStop(0.5, 'rgb(120 90 50 / 0.45)');
    fold.addColorStop(1, 'rgb(120 90 50 / 0)');
    g.fillStyle = fold;
    g.fillRect(270, 0, 100, h);
    for (const x of [36, 356]) {
      bar(g, x, 34, 150, 16, '#3a3f52');
      for (const [i, long] of [248, 236, 250, 214, 244, 250, 190, 246, 130].entries()) {
        bar(g, x, 78 + i * 34, x === 36 ? long : 284 - long / 5, 9, '#b3a999');
      }
    }
    if (!word) return;
    const [x, y] = [at[0] * w, (1 - at[1]) * h];
    g.font = '700 34px "Instrument Sans Variable", "Nirmala UI", sans-serif';
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    const text = short(g, word, 222);
    const wide = g.measureText(text).width + 28;
    fill(g, PAPER, x - 134, y - 30, 268, 60);
    g.fillStyle = '#ffd048';
    g.beginPath();
    g.roundRect(x - wide / 2, y - 26, wide, 52, 8);
    g.fill();
    g.fillStyle = INK;
    g.fillText(text, x, y + 2);
  });
  // The glass shows a part of it, and larger. A clone shares the picture, also on the graphics chip.
  const big = texture.clone();
  big.needsUpdate = true;
  big.repeat.set(...THROUGH);
  return {
    texture,
    big,
    show: (nowWord: string, nowAt: readonly [number, number]) => {
      if (word === nowWord && at[0] === nowAt[0] && at[1] === nowAt[1]) return;
      [word, at] = [nowWord, nowAt];
      redraw.get(texture)?.();
    },
    /** What lies below the glass now. */
    look: (x: number, y: number) => {
      big.offset.set(x - THROUGH[0] / 2, y - THROUGH[1] / 2);
    },
    dispose: () => {
      forget(texture);
      big.dispose();
    },
  };
}

export function tickPicture() {
  const texture = drawn(128, 128, (g, w, h) => {
    fill(g, '#17633d', 0, 0, w, h);
    g.strokeStyle = '#ffffff';
    g.lineWidth = 16;
    g.lineCap = 'round';
    g.lineJoin = 'round';
    g.beginPath();
    g.moveTo(36, 68);
    g.lineTo(56, 88);
    g.lineTo(94, 44);
    g.stroke();
  });
  return { texture, dispose: () => forget(texture) };
}

type Chalk = Pick<LearnState, 'question' | 'steps' | 'answer'>;

const CHALK = '#f4f7ee';
const GOLD = '#ffe08a';

/** The blackboard: the question, or the way to the answer with the answer in gold below it. */
export function boardPicture() {
  let now: Chalk = { question: '', steps: [], answer: '' };
  const texture = drawn(640, 280, (g, w, h) => {
    fill(g, '#2c4a42', 0, 0, w, h);
    for (let i = 0; i < 5; i++)
      fill(g, 'rgb(255 255 255 / 0.05)', 30 + i * 120, 20 + i * 30, 200, 60);
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    // As large as it can be: a short question fills the board, a long one gets small letters.
    const write = (words: string, colour: string, top: number, high: number, largest: number) => {
      if (!words) return;
      let size = largest;
      let lines: string[] = [];
      for (; ; size -= 4) {
        g.font = `700 ${size}px "Shippori Mincho", "Nirmala UI", serif`;
        lines = wrap(words, w - ROUND, (part) => g.measureText(part).width);
        if (lines.length * size * 1.25 <= high || size <= SMALLEST) break;
      }
      const room = Math.max(1, Math.floor(high / (size * 1.25)));
      if (lines.length > room) lines = [...lines.slice(0, room - 1), `${lines[room - 1]} …`];
      g.fillStyle = colour;
      for (const [i, line] of lines.entries()) {
        const y = top + high / 2 + (i - (lines.length - 1) / 2) * size * 1.25;
        g.fillText(short(g, line, w - ROUND), w / 2, y);
      }
    };
    const { question, steps, answer } = now;
    if (!answer) return write(question, CHALK, 14, h - 28, 84);
    // There is room for two short steps. The last ones are the nearest to the answer.
    g.font = '700 40px "Shippori Mincho", "Nirmala UI", serif';
    const shown = steps.filter((step) => g.measureText(step).width <= w - ROUND).slice(-2);
    const each = shown.length === 2 ? 74 : 100;
    for (const [i, step] of shown.entries()) write(step, CHALK, 14 + i * each, each, 48);
    const top = 14 + shown.length * each;
    write(answer, GOLD, top, h - 14 - top, shown.length > 0 ? 64 : 84);
  });
  return {
    texture,
    show: ({ question, steps, answer }: Chalk) => {
      const isSame =
        now.question === question &&
        now.answer === answer &&
        now.steps.length === steps.length &&
        now.steps.every((step, i) => step === steps[i]);
      if (isSame) return;
      now = { question, steps, answer };
      redraw.get(texture)?.();
    },
    dispose: () => forget(texture),
  };
}
/** Smaller chalk cannot be read from where the camera stands. */
const SMALLEST = 28;
/** The cards on the desk stand in front of the edge of the board. */
const ROUND = 76;

/** The fronts of the cards on the desk. The picture has one more part, for all the backs. */
export const FLASH_FRONTS = ['#fffaf0', '#f7c766', '#a9cdf5'];

export function flashPicture() {
  const parts = FLASH_FRONTS.length + 1;
  // A card is never wider than this on a screen, and a larger picture would only need memory.
  const wide = 160;
  const texture = drawn(wide * parts, 112, (g, _, h) => {
    const line = 'rgb(28 35 52 / 0.14)';
    for (const [i, colour] of FLASH_FRONTS.entries()) {
      fill(g, colour, i * wide, 0, wide, h);
      fill(g, line, i * wide, 23, wide, 2);
      g.fillStyle = INK;
      g.textAlign = 'center';
      g.textBaseline = 'middle';
      g.font = '700 62px "Instrument Sans Variable", sans-serif';
      g.fillText('?', i * wide + wide / 2, h / 2 + 12);
    }
    const x = FLASH_FRONTS.length * wide;
    fill(g, '#9fe0cf', x, 0, wide, h);
    fill(g, line, x, 23, wide, 2);
    bar(g, x + 20, 42, 100, 7, '#3f7a6c');
    bar(g, x + 20, 59, 75, 7, '#3f7a6c');
    bar(g, x + 20, 79, 120, 15, INK);
  });
  return { texture, dispose: () => forget(texture) };
}

function forget(texture: CanvasTexture) {
  redraw.delete(texture);
  texture.dispose();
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

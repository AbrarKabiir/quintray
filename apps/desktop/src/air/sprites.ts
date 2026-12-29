/** Small ready-made pictures. Stamping them is far cheaper than drawing a soft circle each time. */

type Sprite = HTMLCanvasElement;

function blank(): [Sprite, CanvasRenderingContext2D] {
  const canvas = document.createElement('canvas');
  canvas.width = 64;
  canvas.height = 64;
  const g = canvas.getContext('2d');
  if (!g) throw new Error('This browser cannot draw on a canvas');
  return [canvas, g];
}

function dot(soft: number, colour = '255,255,255'): Sprite {
  const [canvas, g] = blank();
  const fade = g.createRadialGradient(32, 32, 0, 32, 32, 32);
  fade.addColorStop(0, `rgb(${colour})`);
  fade.addColorStop(soft, `rgba(${colour},.75)`);
  fade.addColorStop(1, `rgba(${colour},0)`);
  g.fillStyle = fade;
  g.fillRect(0, 0, 64, 64);
  return canvas;
}

function dandelionSeed(): Sprite {
  const [canvas, g] = blank();
  g.lineWidth = 2;
  g.lineCap = 'round';
  const stroke = (colour: string, x: number, y: number) => {
    g.strokeStyle = colour;
    g.beginPath();
    g.moveTo(32, 36);
    g.lineTo(x, y);
    g.stroke();
  };
  for (let i = 0; i < 9; i++) {
    const a = -Math.PI * (0.08 + i * 0.105);
    stroke('rgba(255,255,255,.95)', 32 + Math.cos(a) * 24, 36 + Math.sin(a) * 26);
  }
  stroke('rgba(120,90,50,.9)', 33, 56);
  return canvas;
}

export const makeSprites = () => ({
  nearFlake: dot(0.35),
  farFlake: dot(0.6),
  mist: dot(0.08),
  firefly: dot(0.12, '255,226,120'),
  sunDust: dot(0.1, '255,240,190'),
  seed: dandelionSeed(),
});

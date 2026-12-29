import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';

const css = readFileSync(new URL('./styles.css', import.meta.url), 'utf8');
const token = (name: string) => css.match(new RegExp(`--${name}: (#[0-9a-f]{6});`))?.[1] ?? '';

/** How bright a colour is for the eye, as WCAG 2 defines it. */
function light(colour: string): number {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((at) => {
    const part = Number.parseInt(colour.slice(at, at + 2), 16) / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(one: string, other: string): number {
  const [dark = 0, bright = 0] = [light(one), light(other)].sort((a, b) => a - b);
  return (bright + 0.05) / (dark + 0.05);
}

test('black on white is 21 to 1', () => {
  expect(contrast('#000000', '#ffffff')).toBeCloseTo(21);
});

test.each(['ink', 'quiet', 'passed', 'failed'])('%s can be read on every ground', (text) => {
  for (const ground of ['panel', 'soft', 'field']) {
    expect(contrast(token(text), token(ground)), ground).toBeGreaterThanOrEqual(4.5);
  }
});

test('the main button can be read', () => {
  expect(contrast('#ffffff', token('ink'))).toBeGreaterThanOrEqual(4.5);
});

test('the frame of a field and the track of a switch can be seen', () => {
  const panel = readFileSync(new URL('./panel/panel.css', import.meta.url), 'utf8');
  const track = panel.match(/\.switch i \{[^}]*background: (#[0-9a-f]{6})/)?.[1] ?? '';
  const frame = panel.match(/\.panel select \{[^}]*solid (#[0-9a-f]{6})/)?.[1] ?? '';
  expect(contrast(track, token('panel')), 'track').toBeGreaterThanOrEqual(3);
  expect(contrast(frame, token('panel')), 'frame').toBeGreaterThanOrEqual(3);
});

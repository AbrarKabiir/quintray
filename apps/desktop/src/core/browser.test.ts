import { expect, it } from 'vitest';
import { isForBrowser } from './browser';

const press = (code: string, over = {}) => ({
  key: code,
  code,
  ctrlKey: false,
  altKey: false,
  ...over,
});

it('keeps the keys of a browser away from the page', () => {
  expect(isForBrowser(press('F5'))).toBe(true);
  expect(isForBrowser(press('KeyR', { key: 'r', ctrlKey: true }))).toBe(true);
  // The same place on a Bangla keyboard.
  expect(isForBrowser(press('KeyR', { key: 'ৃ', ctrlKey: true }))).toBe(true);
  expect(isForBrowser(press('ArrowLeft', { altKey: true }))).toBe(true);
});

it('leaves everything that a person needs', () => {
  for (const code of ['KeyC', 'KeyV', 'KeyX', 'KeyA', 'KeyZ', 'KeyK', 'Equal', 'Minus', 'Digit0']) {
    expect(isForBrowser(press(code, { ctrlKey: true })), code).toBe(false);
  }
  for (const code of ['KeyR', 'ArrowLeft', 'Tab', 'Enter']) {
    expect(isForBrowser(press(code)), code).toBe(false);
  }
  // AltGr and a letter.
  expect(isForBrowser(press('KeyS', { key: 'ś', ctrlKey: true, altKey: true }))).toBe(false);
});

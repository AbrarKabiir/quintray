import type { Page } from '@playwright/test';
import type { JobState } from '../../src/core/core';
import { expect, open, test } from './look';

const DONE: JobState = { is: 'done', path: 'C:\\a.jpg', proof: 'Checked.', notes: [] };

/** What `src/stats.ts` says about the sound. */
const sound = (page: Page) =>
  page.evaluate(() => {
    const { state, wind, notes } = Reflect.get(window, 'quintray').sound;
    return { state, wind, notes: [...notes] };
  });
const state = (page: Page) => sound(page).then((s) => s.state);
const button = (page: Page) => page.getByRole('button', { name: 'Sound', exact: true });

test('nothing is made or played until it is asked for', async ({ page }) => {
  await page.addInitScript(() => {
    const real = window.AudioContext;
    Object.assign(window, { contexts: 0 });
    window.AudioContext = class extends real {
      constructor() {
        super();
        Reflect.set(window, 'contexts', Reflect.get(window, 'contexts') + 1);
      }
    };
  });
  await open(page);
  await expect(button(page)).toHaveAttribute('aria-pressed', 'false');
  await page.evaluate(() => window.standIn.drop('a.heic'));
  await page.getByRole('button', { name: 'Convert it' }).click();
  await page.evaluate((s) => window.standIn.say('a.heic', s), DONE);
  await expect(page.getByRole('heading', { level: 2 })).toHaveText('Your file is ready');
  expect(await page.evaluate(() => Reflect.get(window, 'contexts'))).toBe(0);
  expect(await sound(page)).toEqual({ state: 'none', wind: 0, notes: [] });
});

test('the button turns it on and off, and the choice is kept', async ({ page }) => {
  await open(page);
  await button(page).click();
  await expect(button(page)).toHaveAttribute('aria-pressed', 'true');
  await expect.poll(() => state(page)).toBe('running');
  expect((await sound(page)).wind).toBeGreaterThan(0);
  const saved = () =>
    page.evaluate(() => window.standIn.calls.findLast(([name]) => name === 'save')?.[1]);
  expect(await saved()).toMatchObject({ sound: true });
  await button(page).click();
  expect(await saved()).toMatchObject({ sound: false });
  // Not only silent: nothing is computed any more.
  await expect.poll(() => state(page)).toBe('suspended');
});

test('a choice from last time waits for the first touch', async ({ page }) => {
  await open(page, 'sound');
  await expect(button(page)).toHaveAttribute('aria-pressed', 'true');
  expect(await state(page)).not.toBe('running');
  await page.mouse.click(400, 40);
  await expect.poll(() => state(page)).toBe('running');
});

test('one note for a file, two at the end, and not a hundred at once', async ({ page }) => {
  await open(page);
  await button(page).click();
  await expect.poll(() => state(page)).toBe('running');
  const names = ['a.heic', 'b.heic', 'c.heic', 'd.heic'];
  await page.evaluate((n) => window.standIn.drop(...n), names);
  await page.getByRole('button', { name: 'Convert all 4' }).click();
  // Turning it on rings two, so that the person hears how loud it is.
  expect((await sound(page)).notes).toEqual(['two']);
  const say = (name: string) =>
    page.evaluate(([n, s]) => window.standIn.say(n, s), [name, DONE] as const);
  await say('a.heic');
  await expect.poll(async () => (await sound(page)).notes).toEqual(['two', 'one']);
  await say('b.heic');
  await say('c.heic');
  await expect(page.getByText('Checked.')).toHaveCount(3);
  expect((await sound(page)).notes).toEqual(['two', 'one']);
  await say('d.heic');
  await expect.poll(async () => (await sound(page)).notes).toEqual(['two', 'one', 'two']);
});

test('the wind rests during a job and when the window is hidden, the notes do not', async ({
  page,
}) => {
  await open(page);
  await button(page).click();
  await expect.poll(async () => (await sound(page)).wind).toBeGreaterThan(0);
  await page.evaluate(() => window.standIn.drop('a.heic'));
  await page.getByRole('button', { name: 'Convert it' }).click();
  await expect.poll(async () => (await sound(page)).wind).toBe(0);
  await expect.poll(() => state(page), { timeout: 8000 }).toBe('suspended');
  await page.evaluate((s) => window.standIn.say('a.heic', s), DONE);
  await expect.poll(async () => (await sound(page)).notes.length).toBe(2);
  await expect.poll(async () => (await sound(page)).wind).toBeGreaterThan(0);

  await page.evaluate(() => {
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => true });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await expect.poll(async () => (await sound(page)).wind).toBe(0);
  await expect.poll(() => state(page), { timeout: 8000 }).toBe('suspended');
});

test('it can be set in the Settings, and how loud', async ({ page }) => {
  await open(page);
  await page.getByRole('button', { name: 'Settings' }).click();
  const loud = page.getByRole('slider', { name: 'Volume' });
  await expect(loud).toHaveCount(0);
  await page.getByRole('switch', { name: 'Sound' }).click();
  await expect(button(page)).toHaveAttribute('aria-pressed', 'true');
  await loud.focus();
  await page.keyboard.press('End');
  const saved = await page.evaluate(
    () => window.standIn.calls.findLast(([name]) => name === 'save')?.[1],
  );
  expect(saved).toMatchObject({ sound: true, volume: 1 });
});

/** Renders it without a loudspeaker and measures the samples. */
const measure = (page: Page, what: 'winter' | 'summer' | 'one' | 'two', volume: number) =>
  page.evaluate(
    async ([what, volume]) => {
      const { soundFor } = await import(/* @vite-ignore */ `/src/sound/${'sound'}.ts`);
      // Longer than one round of the wind, so that the seam is in it.
      const context = new OfflineAudioContext(1, 48_000 * 9, 48_000);
      soundFor(context, what, volume);
      const samples = (await context.startRendering()).getChannelData(0);
      const loud = (from: number, to: number) =>
        Math.sqrt(samples.slice(from, to).reduce((sum, v) => sum + v * v, 0) / (to - from));
      let peak = 0;
      let jump = 0;
      let turns = 0;
      for (let i = 1; i < samples.length; i++) {
        const [a, b] = [samples[i - 1] ?? 0, samples[i] ?? 0];
        peak = Math.max(peak, Math.abs(b));
        jump = Math.max(jump, Math.abs(b - a));
        if (a < 0 !== b < 0) turns++;
      }
      const s = 48_000;
      return { peak, jump, turns, early: loud(0, s), later: loud(4 * s, 5 * s) };
    },
    [what, volume] as const,
  );

test('the wind is soft, never breaks, and is lighter in summer', async ({ page }) => {
  await open(page);
  const winter = await measure(page, 'winter', 0.6);
  const summer = await measure(page, 'summer', 0.6);
  expect(winter.later).toBeGreaterThan(0.002);
  // A click would be one big step from sample to sample, also where the round starts again.
  expect(winter.jump).toBeLessThan(0.02);
  expect(summer.jump).toBeLessThan(0.02);
  expect(summer.turns).toBeGreaterThan(winter.turns);
  expect((await measure(page, 'winter', 1)).peak).toBeLessThan(0.9);
  expect((await measure(page, 'winter', 0)).peak).toBe(0);
});

test('a note is soft at the start and fades away', async ({ page }) => {
  await open(page);
  for (const note of ['one', 'two'] as const) {
    const { peak, jump, early, later } = await measure(page, note, 1);
    expect(peak).toBeLessThan(0.4);
    expect(early).toBeGreaterThan(0.005);
    expect(jump).toBeLessThan(0.05);
    expect(later).toBeLessThan(0.0001);
  }
});

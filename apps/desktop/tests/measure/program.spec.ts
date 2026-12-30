import { copyFileSync, mkdirSync } from 'node:fs';
import path from 'node:path';
import type { Page } from '@playwright/test';
import { type Desk, FIXTURES, press, test, title } from '../app/desk';
import { family, processorShare } from '../app/processes';
import { expect, Quintray } from '../app/quintray';
import { bringToFront, drop, minimise } from '../app/windows';
import { screen } from './screen';

test.use({ settings: { welcomed: true } });

const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));
const middle = (all: number[]) => all.toSorted((a, b) => a - b)[Math.floor(all.length / 2)] ?? 0;
const list = (all: number[]) => all.map((n) => n.toFixed(2)).join(', ');

/** Seconds from the start of the program to the first picture, and to the first frame of the house. */
async function opening(app: Quintray): Promise<{ controls: number; house: number }> {
  const at = await app.page.evaluate(() => {
    const time = (name: string) => performance.getEntriesByName(name)[0]?.startTime ?? 0;
    const zero = performance.timeOrigin;
    return { controls: zero + time('first-contentful-paint'), house: zero + time('house') };
  });
  return { controls: (at.controls - app.started) / 1000, house: (at.house - app.started) / 1000 };
}

test('the window can be used within 2 seconds', async () => {
  const first = await Quintray.open({ settings: { welcomed: true } });
  const { data } = first;
  const fresh = await opening(first);
  await first.close({ keepData: true });
  const again = [];
  for (let i = 0; i < 5; i++) {
    const app = await Quintray.open({ data });
    again.push(await opening(app));
    await app.close({ keepData: i < 4 });
  }
  const controls = again.map((one) => one.controls);
  console.log(`  very first start: ${fresh.controls.toFixed(2)} s`);
  console.log(
    `  later starts: ${list(controls)} s, the house at ${list(again.map((o) => o.house))} s`,
  );
  for (const one of [fresh, ...again]) expect(one.house).toBeGreaterThan(one.controls);
  expect(fresh.controls).toBeLessThan(2);
  expect(Math.max(...controls)).toBeLessThan(2);
});

test('a window that lies open costs next to nothing', async ({ app }) => {
  await app.houseAtRest();
  await app.page.mouse.move(300, 300);
  const { share, parts } = await app.untouched(50_000, async () => ({
    share: await processorShare(app.id, 10),
    parts: family(app.id),
  }));
  const memory = parts.reduce((sum, part) => sum + part.memory, 0);
  console.log(
    `  ${share.toFixed(2)}% processor, ${memory.toFixed(0)} MB in ${parts.length} processes`,
  );
  for (const { name, memory } of parts) console.log(`    ${name} ${memory} MB`);
  expect(share).toBeLessThan(1);
  expect(memory).toBeLessThan(300);
});

// The pictures are as large as the window, so a large screen may need more (ADR 10).
for (const [width, height] of [
  [1920, 1080],
  [2560, 1440],
] as const) {
  test(`memory on a screen of ${width} x ${height}`, async ({ app }) => {
    await screen(app.page, width, height);
    await app.houseAtRest();
    const memory = await app.untouched(10_000, async () =>
      family(app.id).reduce((sum, part) => sum + part.memory, 0),
    );
    console.log(`  ${memory.toFixed(0)} MB`);
    expect(memory).toBeLessThan(500);
  });
}

test('nothing is drawn 5 seconds after the window was minimised', async () => {
  const app = await Quintray.open({ settings: { welcomed: true } });
  bringToFront(app);
  await app.houseAtRest();
  expect((await app.stats()).air.moving).toBe(true);
  minimise(app);
  await pause(5000);
  const before = await app.stats();
  const share = await processorShare(app.id, 5);
  const after = await app.stats();
  await app.close();
  console.log(`  minimised: ${share.toFixed(2)}% processor`);
  expect(after.air.frames).toBe(before.air.frames);
  expect(after.house.frames).toBe(before.house.frames);
  expect(share).toBeLessThan(1);
});

/** Seconds from the click to the end of the work, as the page sees it. */
const work = (page: Page) =>
  page.evaluate(async () => {
    const button = [...document.querySelectorAll('button')].find((b) =>
      /^Convert (it|all)/.test(b.textContent ?? ''),
    );
    const from = performance.now();
    button?.click();
    while (!/ready/.test(document.querySelector('.panel h2')?.textContent ?? '')) {
      await new Promise((done) => setTimeout(done, 10));
    }
    return (performance.now() - from) / 1000;
  });

/** The same work with the scene and with reduced motion, in turns, so that both meet the same PC. */
async function slowerWithTheScene(
  app: Quintray,
  input: (round: number) => string,
  waiting: string,
): Promise<{ seconds: number; share: number }> {
  const { page } = app;
  const times: Record<'moving' | 'still', number[]> = { moving: [], still: [] };
  // The first one warms the disk and the encoder up and is not counted.
  const modes = ['still', 'moving', 'still', 'still', 'moving', 'moving', 'still'] as const;
  for (const [round, mode] of modes.entries()) {
    await page.emulateMedia({ reducedMotion: mode === 'still' ? 'reduce' : 'no-preference' });
    drop(app, input(round));
    await expect(title(app)).toHaveText(waiting);
    await app.houseAtRest();
    times[mode].push(await work(page));
    await press(app, 'Convert something else');
  }
  times.still.shift();
  const seconds = middle(times.moving) - middle(times.still);
  const share = seconds / middle(times.still);
  console.log(`  with the scene ${list(times.moving)} s, without ${list(times.still)} s`);
  console.log(`  ${seconds.toFixed(2)} s or ${(share * 100).toFixed(1)}% slower with the scene`);
  return { seconds, share };
}

// The ride into the machine and the snow coming to rest cost the same for a short video and a long
// one. So this is a limit in seconds and not a share (ADR 10).
test('the house costs a video one second at most', async ({ desk, app }) => {
  const video = desk.old('old.avi', 60);
  const { seconds } = await slowerWithTheScene(app, () => video, '1 file to convert');
  expect(seconds).toBeLessThanOrEqual(1);
});

/** A folder with many small photos, as from a phone. */
function photos(desk: Desk, count: number, name = 'Photos'): string {
  const folder = desk.path(name);
  mkdirSync(folder);
  for (let i = 0; i < count; i++) {
    copyFileSync(path.join(FIXTURES, 'photo.jpg'), path.join(folder, `IMG_${1000 + i}.jpg`));
  }
  return folder;
}

test('the house does not slow a batch of photos down', async ({ desk, app }) => {
  // A new folder each time, or it would find the pictures from the round before.
  const folder = (round: number) => photos(desk, 200, `Photos ${round}`);
  const { share } = await slowerWithTheScene(app, folder, '200 files to convert');
  expect(share).toBeLessThan(0.03);
});

test('500 photos', async ({ desk, app }) => {
  const { page } = app;
  const folder = photos(desk, 500);
  await page.evaluate(() => {
    const seen = { dropped: 0, shown: 0, longest: 0 };
    Object.assign(window, { seen });
    new PerformanceObserver((list) => {
      for (const { duration } of list.getEntries()) seen.longest = Math.max(seen.longest, duration);
    }).observe({ entryTypes: ['longtask'] });
    new MutationObserver(() => {
      const over = document.querySelector('.app')?.classList.contains('over');
      if (over) seen.dropped = 0;
      else seen.dropped ||= performance.now();
      if (!seen.shown && document.querySelectorAll('.rows li').length >= 500) {
        requestAnimationFrame(() => setTimeout(() => (seen.shown = performance.now())));
      }
    }).observe(document.body, { subtree: true, childList: true, attributes: true });
  });
  drop(app, folder);
  await expect(title(app)).toHaveText('500 files to convert');
  const seen = async () => {
    await pause(200);
    const now = await page.evaluate(() => {
      const seen = Reflect.get(window, 'seen');
      const was = { ...seen };
      seen.longest = 0;
      return was as { dropped: number; shown: number; longest: number };
    });
    return now;
  };
  const list = await seen();
  console.log(
    `  500 rows ${(list.shown - list.dropped).toFixed(0)} ms after the drop, longest task ${list.longest.toFixed(0)} ms`,
  );
  await press(app, 'Convert all 500');
  await pause(1500);
  await seen();
  await pause(5000);
  const working = await seen();
  const memory = family(app.id).reduce((sum, part) => sum + part.memory, 0);
  console.log(
    `  while converting: longest task ${working.longest.toFixed(0)} ms, ${memory.toFixed(0)} MB`,
  );
  const clicked = Date.now();
  await press(app, 'Stop all');
  await expect(title(app)).toHaveText(/of 500 are ready|Stopped/);
  console.log(`  stopped ${Date.now() - clicked} ms after the click`);
  expect(list.shown - list.dropped).toBeLessThan(1000);
  expect(working.longest).toBeLessThan(100);
});

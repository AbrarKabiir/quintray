import type { Page } from '@playwright/test';
import { TOOLS } from '../../src/scene/seasons';
import { TOOL_NAMES } from '../../src/words';
import { processorShare } from '../app/processes';
import { expect, type Quintray, test } from '../app/quintray';

const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));
const SEASONS = ['Winter', 'Summer'] as const;

async function screen(page: Page, width: number, height: number) {
  const session = await page.context().newCDPSession(page);
  await session.send('Emulation.setDeviceMetricsOverride', {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await pause(500);
}

/** Clicks and records the time between frames for as long as the house moves. */
const change = (page: Page, button: string) =>
  page.evaluate(async (name) => {
    const target = [...document.querySelectorAll('button')].find(
      (b) => b.textContent === name || b.getAttribute('aria-label') === name,
    );
    const gaps: number[] = [];
    const tasks: number[] = [];
    const observer = new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) tasks.push(entry.duration);
    });
    observer.observe({ entryTypes: ['longtask'] });
    let last = performance.now();
    let run = true;
    const frame = () => {
      const now = performance.now();
      gaps.push(now - last);
      last = now;
      if (run) requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);
    const clicked = performance.now();
    target?.click();
    const blocked = performance.now() - clicked;
    await new Promise((done) => setTimeout(done, 1000));
    run = false;
    observer.disconnect();
    gaps.shift();
    return { gaps, blocked: Math.max(blocked, ...tasks) };
  }, button);

const speed = (gaps: number[]) => (1000 * gaps.length) / gaps.reduce((a, b) => a + b, 0);

for (const [width, height, wanted] of [
  [1920, 1080, 60],
  [1366, 720, 60],
] as const) {
  test(`the house at ${width} x ${height}`, async ({ app }) => {
    const { page } = app;
    await screen(page, width, height);
    await pause(4000);
    const rows = [];
    for (const season of SEASONS) {
      const turned = await change(page, season);
      rows.push({ what: `to ${season}`, ...turned });
      for (const tool of [...TOOLS.slice(1), TOOLS[0]]) {
        rows.push({ what: `${season}, ${tool}`, ...(await change(page, TOOL_NAMES[tool])) });
      }
    }
    const { house } = await app.stats();
    for (const { what, gaps, blocked } of rows) {
      const slowest = Math.max(...gaps).toFixed(0);
      console.log(
        `  ${what.padEnd(18)} ${speed(gaps).toFixed(1)} fps, slowest frame ${slowest} ms, blocked ${blocked.toFixed(0)} ms`,
      );
    }
    const average = speed(rows.flatMap((row) => row.gaps));
    console.log(`  average ${average.toFixed(1)} fps at sharpness ${house.sharpness}`);
    expect(Math.max(...rows.map((row) => row.blocked))).toBeLessThan(50);
    // The screen shows 60 a second, so 57 allows for a frame lost here and there.
    expect(average).toBeGreaterThan(wanted * 0.95);
    expect(house.sharpness).toBe(1);
  });
}

async function airCost(app: Quintray, name: string) {
  const before = await app.stats();
  const share = await processorShare(app.id, 8);
  const { air, house } = await app.stats();
  const frames = air.frames - before.air.frames;
  const perFrame = (air.scriptMs - before.air.scriptMs) / frames;
  console.log(
    `  ${name}: ${perFrame.toFixed(2)} ms of script a frame, ${share.toFixed(1)}% processor, ${air.count} specks`,
  );
  expect(house.frames).toBe(before.house.frames);
  expect(perFrame).toBeLessThan(1);
  return share;
}

test('the air is cheap in both seasons', async ({ app }) => {
  const { page } = app;
  await screen(page, 1920, 1080);
  const shares = [];
  for (const [season, tool, name] of [
    ['Winter', 'Convert', 'snow'],
    ['Summer', 'Convert', 'seeds'],
    ['Summer', 'Find', 'fireflies'],
  ] as const) {
    await page.getByRole('button', { name: season }).click();
    await page.getByRole('button', { name: tool }).click();
    await app.houseAtRest();
    shares.push(await airCost(app, name));
  }
  expect(Math.max(...shares)).toBeLessThan(3);
});

test('nothing is drawn 45 seconds after the last input', async ({ app }) => {
  await app.page.mouse.move(300, 300);
  // 45 seconds, and the few in which the snow comes to rest.
  const { before, share, after } = await app.untouched(50_000, async () => ({
    before: await app.stats(),
    share: await processorShare(app.id, 5),
    after: await app.stats(),
  }));
  console.log(`  at rest: ${share.toFixed(2)}% processor`);
  expect(after.air.frames).toBe(before.air.frames);
  expect(after.house.frames).toBe(before.house.frames);
  expect(share).toBeLessThan(1);
});

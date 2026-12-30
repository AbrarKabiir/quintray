import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { type Desk, FIXTURES, press, test, title } from '../app/desk';
import { family } from '../app/processes';
import { ENGINES, expect, type Quintray } from '../app/quintray';
import { drop } from '../app/windows';

test.use({ settings: { welcomed: true } });

const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));
const middle = (all: number[]) => all.toSorted((a, b) => a - b)[Math.floor(all.length / 2)] ?? 0;
const list = (all: number[]) => all.map((n) => n.toFixed(2)).join(', ');
const main = (app: Quintray) => app.page.locator('.panel .main');
const choose = (app: Quintray, name: string) =>
  app.page.getByRole('radio', { name, exact: true }).click();
const memoryOf = (app: Quintray) => family(app.id).reduce((sum, part) => sum + part.memory, 0);

/** A book out of the pages of one fixture. It is made by qpdf, so nothing has to be downloaded. */
function book(desk: Desk, name: string, count: number): string {
  const from = path.join(FIXTURES, 'notes.pdf');
  const times = Array.from({ length: count / 3 }, () => [from, '1-3']).flat();
  const to = desk.path(name);
  execFileSync(path.join(ENGINES, 'qpdf/qpdf.exe'), ['--empty', '--pages', ...times, '--', to]);
  return to;
}

/** The longest time in which the page did not listen, since the last question. */
async function longest(app: Quintray): Promise<number> {
  await pause(200);
  return app.page.evaluate(() => {
    const all = (Reflect.get(window, 'tasks') as number[] | undefined) ?? [];
    if (!Reflect.has(window, 'tasks')) {
      Reflect.set(window, 'tasks', all);
      new PerformanceObserver((seen) => {
        for (const { duration } of seen.getEntries()) all.push(duration);
      }).observe({ entryTypes: ['longtask'] });
    }
    return Math.max(0, ...all.splice(0));
  });
}

test('a book of 900 pages', async ({ desk, app }) => {
  const { page } = app;
  // Not `expect`: when its first look finds nothing, Playwright describes the whole page. With 900
  // pages that takes four seconds and 300 MB, and would be all that is measured here.
  const picture = (at: number) =>
    page.waitForFunction(
      (at) =>
        document.querySelector<HTMLImageElement>(`.prints [data-page="${at}"] img`)?.naturalWidth,
      at,
    );
  const file = book(desk, 'book.pdf', 900);
  await longest(app);
  const dropped = Date.now();
  drop(app, file);
  await expect(title(app)).toHaveText('What does your PDF need?');
  const looked = Date.now() - dropped;
  await choose(app, 'Pages');
  await picture(0);
  console.log(
    `  looked at after ${looked} ms, its pages ${Date.now() - dropped - looked} ms later`,
  );
  console.log(`  longest task ${(await longest(app)).toFixed(0)} ms`);
  expect(looked).toBeLessThan(5000);

  // From the first page to the last, as somebody who looks for something.
  await page.locator('.prints [data-page="0"]').click();
  for (let i = 0; i < 60; i++) {
    await page.mouse.wheel(0, 2500);
    await pause(60);
  }
  await page.keyboard.press('End');
  await picture(899);
  const rolling = await longest(app);
  const most = memoryOf(app);
  // SPEC section 6 limits the memory of a window that rests. WebView2 lets go of old pictures by and by.
  const rest = await app.untouched(30_000, async () => memoryOf(app));
  console.log(`  rolling: longest task ${rolling.toFixed(0)} ms, ${most.toFixed(0)} MB`);
  console.log(`  30 s later: ${rest.toFixed(0)} MB`);
  expect(rolling).toBeLessThan(100);
  expect(rest).toBeLessThan(500);

  await press(app, 'Leave out');
  const from = Date.now();
  await main(app).click();
  await expect(title(app)).toHaveText('Your new PDF is ready', { timeout: 120_000 });
  console.log(`  899 pages saved and checked in ${((Date.now() - from) / 1000).toFixed(1)} s`);
});

/** Seconds from the click to the end, as the page sees it. */
const work = (app: Quintray, done: string) =>
  app.page.evaluate(async (done) => {
    const from = performance.now();
    document.querySelector<HTMLButtonElement>('.panel .main')?.click();
    while (document.querySelector('.panel h2')?.textContent !== done) {
      await new Promise((again) => setTimeout(again, 10));
    }
    return (performance.now() - from) / 1000;
  }, done);

for (const [what, name, waiting, done] of [
  ['reading a scan', 'scan.pdf', 'Read it', 'Your scan, as text'],
  ['joining', 'notes.pdf', /^Join/, 'Your PDF is ready'],
] as const) {
  test(`the house costs ${what} one second at most`, async ({ desk, app }) => {
    const files = [desk.copy(name)];
    if (what === 'joining') files.push(desk.copy('turned.pdf'));
    const times: Record<'moving' | 'still', number[]> = { moving: [], still: [] };
    // The first one warms the disk up and is not counted.
    const modes = ['still', 'moving', 'still', 'still', 'moving', 'moving', 'still'] as const;
    for (const mode of modes) {
      await app.page.emulateMedia({ reducedMotion: mode === 'still' ? 'reduce' : 'no-preference' });
      drop(app, ...files);
      await expect(main(app)).toHaveText(waiting);
      await app.houseAtRest();
      times[mode].push(await work(app, done));
      await press(app, 'Do something else');
    }
    times.still.shift();
    const seconds = middle(times.moving) - middle(times.still);
    console.log(`  with the scene ${list(times.moving)} s, without ${list(times.still)} s`);
    console.log(`  ${seconds.toFixed(2)} s slower with the scene`);
    expect(seconds).toBeLessThanOrEqual(1);
  });
}

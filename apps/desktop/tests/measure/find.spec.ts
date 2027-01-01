import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { Desk } from '../app/desk';
import { row, test } from '../app/desk';
import { family, processorShare } from '../app/processes';
import { expect, Quintray } from '../app/quintray';
import { drop } from '../app/windows';
import { list, longest, memoryOf, middle, pause } from './clock';

const settings = { welcomed: true, indexOnBattery: true };
test.use({ settings });

const ROOT = path.resolve(import.meta.dirname, '../../../..');
const KEPT = path.join(ROOT, 'target/made-for-tests/a thousand files');

/** The thousand files that the tests of the core use: notes, code, PDFs, Word, slides and chats. */
function thousand(desk: Desk): string {
  if (!existsSync(KEPT)) {
    const half = `${KEPT} half`;
    rmSync(half, { recursive: true, force: true });
    execFileSync(
      'cargo',
      ['test', '-p', 'quintray-core', '--test', 'speed', '--', '--ignored', 'a_folder_for'],
      { cwd: ROOT, env: { ...process.env, QUINTRAY_FILL: half }, stdio: 'ignore' },
    );
    renameSync(half, KEPT);
  }
  const folder = desk.path('Everything');
  cpSync(KEPT, folder, { recursive: true });
  return folder;
}

const room = (app: Quintray) =>
  app.page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
const field = (app: Quintray) => app.page.getByLabel('Search your files');
/** The line about the index is gone, so everything is read. */
const isRead = async (app: Quintray) => {
  await expect(app.page.locator('.panel')).toContainText(/9\d\d files can be searched/, {
    timeout: 120_000,
  });
  await expect(app.page.locator('.index-line')).toHaveCount(0, { timeout: 120_000 });
};

/** Milliseconds from the last letter until its answer stands on the page. */
const search = (app: Quintray, asked: string) =>
  app.page.evaluate(async (asked) => {
    const field = document.querySelector<HTMLInputElement>('.ask-for');
    const said = () => document.querySelector('.for-ears[role=status]')?.textContent ?? '';
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
    const from = performance.now();
    set?.call(field, asked);
    field?.dispatchEvent(new InputEvent('input', { bubbles: true }));
    while (!said().includes(`“${asked}”`)) {
      if (performance.now() - from > 5000) throw new Error(`no answer to ${asked}: ${said()}`);
      await new Promise((next) => requestAnimationFrame(next));
    }
    return performance.now() - from;
  }, asked);

test('a thousand files are read, and every search answers within 100 ms', async ({ desk, app }) => {
  const folder = thousand(desk);
  await room(app);
  await longest(app);
  const from = Date.now();
  drop(app, folder);
  await expect(app.page.locator('.index-line')).toBeVisible();
  let most = 0;
  while ((await app.page.locator('.index-line').count()) > 0) {
    most = Math.max(most, memoryOf(app));
    await pause(300);
  }
  await isRead(app);
  const reading = await longest(app);
  console.log(`  read in ${((Date.now() - from) / 1000).toFixed(1)} s, at most ${most} MB`);
  console.log(`  longest task while reading: ${reading.toFixed(0)} ms`);
  expect(reading).toBeLessThan(100);

  const asked = ['the', 'pro', 'sch mem', 'deadlock banker', '"of the"', 'মেমোরি', 'bankre'];
  for (let i = 3; i < 98; i += 5) asked.push(`anchor${String(i * 10 + (i % 10)).padStart(5, '0')}`);
  const times = [];
  for (const words of asked) {
    times.push(await search(app, words));
    await pause(60);
  }
  console.log(
    `  a search: ${middle(times).toFixed(0)} ms, the slowest ${Math.max(...times).toFixed(0)} ms`,
  );
  console.log(`  ${list(times)}`);
  expect(Math.max(...times)).toBeLessThan(100);
});

test('watched folders cost next to nothing', async ({ desk, app }) => {
  const folder = thousand(desk);
  await room(app);
  drop(app, folder);
  await isRead(app);
  await app.houseAtRest();
  await app.page.mouse.move(300, 300);
  const { share, parts } = await app.untouched(50_000, async () => ({
    share: await processorShare(app.id, 20),
    parts: family(app.id),
  }));
  const memory = parts.reduce((sum, part) => sum + part.memory, 0);
  console.log(`  ${share.toFixed(2)}% processor, ${memory.toFixed(0)} MB`);
  for (const { name, memory } of parts) console.log(`  ${name} ${memory.toFixed(0)} MB`);
  // No helper stays behind when everything is read.
  expect(parts.map(({ name }) => name)).not.toContain('quintray-pages.exe');
  expect(share).toBeLessThan(1);
  expect(memory).toBeLessThan(300);

  // One new file is found soon, and nothing else is read again.
  const from = Date.now();
  await field(app).fill('zebrafish');
  writeFileSync(path.join(folder, 'new.txt'), 'a zebrafish');
  await expect(row(app, 'new.txt')).toBeVisible({ timeout: 20_000 });
  console.log(`  a new file is found after ${((Date.now() - from) / 1000).toFixed(1)} s`);
});

test('a start with a thousand known files takes no longer', async ({ desk }) => {
  const folder = thousand(desk);
  const first = await Quintray.open({ settings });
  await first.pretendFocus(true);
  await room(first);
  drop(first, folder);
  await isRead(first);
  const { data } = first;
  await first.close({ keepData: true });
  const starts = [];
  for (let i = 0; i < 3; i++) {
    const app = await Quintray.open({ data });
    starts.push(
      await app.page.evaluate(
        (started) =>
          (performance.timeOrigin +
            (performance.getEntriesByName('first-contentful-paint')[0]?.startTime ?? 0) -
            started) /
          1000,
        app.started,
      ),
    );
    await app.pretendFocus(true);
    await room(app);
    await field(app).fill('deadlock');
    await expect(app.page.locator('.hits li').first()).toBeVisible();
    await app.close({ keepData: i < 2 });
  }
  console.log(`  later starts: ${list(starts)} s`);
  expect(Math.max(...starts)).toBeLessThan(2);
});

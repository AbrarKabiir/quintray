import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { type Desk, press, test, title } from '../app/desk';
import { family, processorShare } from '../app/processes';
import { expect, Quintray } from '../app/quintray';
import { drop } from '../app/windows';
import { list, longest, memoryOf, middle, pause } from './clock';

const settings = { welcomed: true, indexOnBattery: true };
test.use({ settings });

const climb = (app: Quintray) =>
  app.page.getByRole('navigation').getByRole('button', { name: 'Study' }).click();
const tray = (app: Quintray, name: string) =>
  app.page.getByRole('radio', { name, exact: true }).click();

const COUNT = 10_000;
/** More than anybody learns in four years at a university. */
function cards(desk: Desk): string {
  const lines = Array.from({ length: COUNT }, (_, i) => {
    const words = `term${(i * 7919) % COUNT} means what lecture ${i % 28} says about it, ${'and why '.repeat(i % 9)}so`;
    return `What is number ${i} of the course?\t${words}\tcourse${i % 40} exam`;
  });
  return desk.write('all.txt', `#separator:tab\n#tags column:3\n${lines.join('\n')}\n`);
}

/** Milliseconds until `is` holds on the page, counted from a key or from letters in a field. */
const until = (app: Quintray, what: { key: string } | { search: string }) =>
  app.page.evaluate(async (what) => {
    const seen = () =>
      'key' in what
        ? `${document.querySelector('.question')?.textContent}${document.querySelector('.grades') !== null}`
        : document.querySelector('.rows.cards')?.textContent;
    const before = seen();
    const from = performance.now();
    if ('key' in what) {
      const press = { key: what.key, bubbles: true, cancelable: true };
      window.dispatchEvent(new KeyboardEvent('keydown', press));
    } else {
      const field = document.querySelector<HTMLInputElement>('.look-in-cards');
      const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
      set?.call(field, what.search);
      field?.dispatchEvent(new InputEvent('input', { bubbles: true }));
    }
    while (seen() === before) {
      if (performance.now() - from > 5000) throw new Error(`nothing changed: ${before}`);
      await new Promise((next) => requestAnimationFrame(next));
    }
    return performance.now() - from;
  }, what);

test('ten thousand cards are as quick as ten', async ({ desk, app }) => {
  await climb(app);
  const file = cards(desk);
  await longest(app);
  const from = Date.now();
  drop(app, file);
  await expect(app.page.locator('.panel')).toContainText('10,000 cards added', {
    timeout: 60_000,
  });
  const reading = await longest(app);
  console.log(`  brought in after ${((Date.now() - from) / 1000).toFixed(1)} s`);
  console.log(`  longest task meanwhile: ${reading.toFixed(0)} ms, ${memoryOf(app).toFixed(0)} MB`);
  expect(reading).toBeLessThan(100);

  const searches = [];
  for (const search of ['term77', 'lecture 9', 'course12', 'number 9999', 'exam so', 'term20']) {
    searches.push(await until(app, { search }));
    await pause(60);
  }
  console.log(`  a search: ${list(searches)} ms`);
  expect(Math.max(...searches)).toBeLessThan(100);

  await app.page.getByLabel('Search your cards').fill('');
  await app.page.getByLabel(/^New cards a day/).fill('200');
  await tray(app, 'Today');
  await expect(title(app)).toHaveText('200 cards left today');
  const answers = [];
  for (let i = 0; i < 40; i++) {
    await press(app, 'Show the answer');
    await expect(app.page.locator('.grades')).toBeVisible();
    answers.push(await until(app, { key: String((i % 4) + 1) }));
  }
  console.log(
    `  an answer: ${middle(answers).toFixed(0)} ms, the slowest ${Math.max(...answers).toFixed(0)} ms`,
  );
  expect(Math.max(...answers)).toBeLessThan(100);
});

test('all five rooms rest, and need no more than before', async ({ desk }) => {
  test.setTimeout(300_000);
  const data = mkdtempSync(path.join(tmpdir(), 'quintray-test-'));
  const first = await Quintray.open({ data, settings });
  await first.pretendFocus(true);
  await climb(first);
  drop(first, cards(desk));
  await expect(first.page.locator('.panel')).toContainText('10,000 cards added', {
    timeout: 60_000,
  });
  await first.close({ keepData: true });

  const app = await Quintray.open({ data });
  await app.pretendFocus(true);
  const start = await app.page.evaluate(
    (started) =>
      (performance.timeOrigin +
        (performance.getEntriesByName('first-contentful-paint')[0]?.startTime ?? 0) -
        started) /
      1000,
    app.started,
  );
  console.log(`  a start with all cards: ${start.toFixed(2)} s`);
  expect(start).toBeLessThan(2);
  // Somebody has been in every room.
  for (const name of ['Documents', 'Share', 'Find', 'Study']) {
    await app.page.getByRole('navigation', { name: 'Tools' }).getByRole('button', { name }).click();
    await app.houseAtRest();
  }
  await app.page.mouse.move(300, 300);
  const { share, parts } = await app.untouched(50_000, async () => ({
    share: await processorShare(app.id, 20),
    parts: family(app.id),
  }));
  const memory = parts.reduce((sum, part) => sum + part.memory, 0);
  console.log(`  ${share.toFixed(2)}% processor, ${memory.toFixed(0)} MB`);
  for (const { name, memory } of parts) console.log(`  ${name} ${memory.toFixed(0)} MB`);
  await app.close();
  expect(share).toBeLessThan(1);
  expect(memory).toBeLessThan(300);
});

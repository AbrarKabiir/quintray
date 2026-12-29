import { INK } from '../../src/scene/measures';
import { ENDED, press, row, test, title } from './desk';
import { expect, type Quintray } from './quintray';
import { drop } from './windows';

test.use({ settings: { welcomed: true } });

const [GREEN, RED] = ['#17633d', '#a3202a'];
const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));

/** What is drawn on the belt, from left to right, when everything has come to rest. */
async function belt(app: Quintray): Promise<[string, string, string][]> {
  await app.houseAtRest();
  const { belt } = (await app.stats()).house;
  return belt
    .toSorted((a, b) => a.x - b.x)
    .map(({ label, colour, x }) => [label, colour, x < -0.2 ? 'left' : x > 0.2 ? 'right' : 'in']);
}

test('files wait on the left, and leave on the right or come back', async ({ desk, app }) => {
  const { page } = app;
  expect(await belt(app)).toEqual([]);
  drop(app, desk.copy('photo.heic'), desk.copy('clip.mkv'), desk.cut('photo.png', 'cut.png'));
  await expect(title(app)).toHaveText('3 files to convert');
  // The first one that was dropped is nearest to the machine.
  expect(await belt(app)).toEqual([
    ['PNG', INK, 'left'],
    ['MKV', INK, 'left'],
    ['HEIC', INK, 'left'],
  ]);
  await page.screenshot({ path: 'test-results/belt/waiting.png' });

  await press(app, 'Convert all 3');
  await expect(title(app)).toHaveText('2 of 3 are ready', { timeout: ENDED });
  expect(await belt(app)).toEqual([
    ['PNG', RED, 'left'],
    ['MP4', GREEN, 'right'],
    ['JPG', GREEN, 'right'],
  ]);
  await page.screenshot({ path: 'test-results/belt/done-winter.png' });
  await press(app, 'Summer');
  await app.houseAtRest();
  await page.screenshot({ path: 'test-results/belt/done-summer.png' });

  await press(app, 'Convert something else');
  expect(await belt(app)).toEqual([]);
});

test('nothing moves while a file is in the machine', async ({ desk, app }) => {
  const { page } = app;
  drop(app, desk.video('long.mp4', 120));
  await page.getByRole('combobox', { name: 'Convert long.mp4 to' }).selectOption('webm');
  await app.houseAtRest();
  const before = (await app.stats()).house.frames;
  await press(app, 'Convert it');
  expect(await belt(app)).toEqual([['MP4', INK, 'in']]);
  const ride = (await app.stats()).house.frames - before;
  expect(ride).toBeGreaterThan(10);
  await page.screenshot({ path: 'test-results/belt/working.png' });
  // The snow comes to rest in about 4 seconds.
  await expect.poll(async () => (await app.stats()).air.moving, { timeout: 10_000 }).toBe(false);

  const from = await app.stats();
  await pause(4000);
  const to = await app.stats();
  await expect(row(app, 'long.mp4')).toContainText(/Converting to WebM, \d+%/);
  expect(to.rows).toBeGreaterThan(from.rows);
  expect([to.house.frames, to.air.frames]).toEqual([from.house.frames, from.air.frames]);

  await page.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(row(app, 'long.mp4')).toContainText('Stopped.');
  expect(await belt(app)).toEqual([['MP4', INK, 'left']]);
  await expect.poll(async () => (await app.stats()).air.moving).toBe(true);
});

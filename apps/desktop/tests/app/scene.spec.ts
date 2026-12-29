import { TOOLS } from '../../src/scene/seasons';
import { TOOL_NAMES } from '../../src/words';
import { expect, Quintray, test } from './quintray';
import { bringToFront, minimise, restore } from './windows';

const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));

test('all ten skies, within the budget at every moment', async ({ app }) => {
  const { page } = app;
  await expect(page).toHaveTitle('Quintray');
  await expect(page.locator('.house canvas')).toBeVisible();
  const most = { calls: 0, triangles: 0 };
  const watch = async (ms: number) => {
    const until = Date.now() + ms;
    while (Date.now() < until) {
      const { house } = await app.stats();
      most.calls = Math.max(most.calls, house.calls);
      most.triangles = Math.max(most.triangles, house.triangles);
      await pause(40);
    }
  };
  for (const season of ['Winter', 'Summer']) {
    await page.getByRole('button', { name: season }).click();
    for (const tool of TOOLS) {
      await page.getByRole('button', { name: TOOL_NAMES[tool], exact: true }).click();
      await expect(page.getByRole('heading', { name: TOOL_NAMES[tool] })).toBeVisible();
      await watch(1900);
      await expect(page.locator('.skies img')).toHaveCount(1);
      await expect(page.locator('.skies img')).toHaveAttribute(
        'src',
        new RegExp(`${season.toLowerCase()}-${tool}`),
      );
      await page.screenshot({ path: `test-results/skies/${season}-${tool}.png` });
    }
  }
  console.log(`  most: ${most.calls} draw calls, ${most.triangles} triangles`);
  expect(most.calls).toBeGreaterThan(0);
  expect(most.calls).toBeLessThanOrEqual(100);
  expect(most.triangles).toBeLessThanOrEqual(100_000);
});

test('a room opens when it is clicked', async ({ app }) => {
  const { page } = app;
  await app.houseAtRest();
  const box = await page.locator('.house canvas').boundingBox();
  if (!box) throw new Error('the house is not there');
  // The library is above the post room, on the right of the house.
  await page.mouse.click(box.x + box.width * 0.47, box.y + box.height * 0.56);
  await expect(page.getByRole('heading', { name: 'Find' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Find' })).toHaveAttribute('aria-current', 'true');
});

test('the season changes by mouse and by keyboard', async ({ app }) => {
  const { page } = app;
  const winter = page.getByRole('button', { name: 'Winter' });
  const summer = page.getByRole('button', { name: 'Summer' });
  await expect(winter).toHaveAttribute('aria-pressed', 'true');
  await summer.click();
  await expect(summer).toHaveAttribute('aria-pressed', 'true');
  await expect.poll(async () => (await app.stats()).air.kind).toBe('seeds');
  await winter.focus();
  await page.keyboard.press('Enter');
  await expect(winter).toHaveAttribute('aria-pressed', 'true');
  await expect.poll(async () => (await app.stats()).air.kind).toBe('snow');
});

test('a still house is not drawn again, and snow never wakes it', async ({ app }) => {
  await app.houseAtRest();
  const before = await app.stats();
  await pause(2000);
  const after = await app.stats();
  expect(after.air.frames).toBeGreaterThan(before.air.frames + 20);
  expect(after.air.frames).toBeLessThan(before.air.frames + 66);
  expect(after.house.frames).toBe(before.house.frames);
});

test('nothing at all is drawn 5 seconds after the window loses focus', async ({ app }) => {
  await app.houseAtRest();
  await app.pretendFocus(false);
  await app.page.evaluate(() => {
    Object.defineProperty(document, 'hasFocus', { value: () => false });
    window.dispatchEvent(new Event('blur'));
  });
  await pause(5000);
  const before = await app.stats();
  await pause(1500);
  const after = await app.stats();
  expect(after.air.moving).toBe(false);
  expect(after.air.frames).toBe(before.air.frames);
  expect(after.house.frames).toBe(before.house.frames);
});

test('a minimised window rests, and goes on when it is back', async () => {
  // Without the pretended focus, because that also makes the page believe that it is seen.
  const app = await Quintray.open({ settings: { welcomed: true } });
  const { page } = app;
  bringToFront(app);
  await app.houseAtRest();
  expect((await app.stats()).air.moving).toBe(true);
  minimise(app);
  await pause(5000);
  const before = await app.stats();
  await pause(3000);
  const after = await app.stats();
  expect(after.air.frames).toBe(before.air.frames);
  expect(after.house.frames).toBe(before.house.frames);
  restore(app);
  bringToFront(app);
  await expect.poll(async () => (await app.stats()).air.moving).toBe(true);
  await page.getByRole('button', { name: 'Settings' }).click();
  await expect(page.getByRole('heading', { name: 'Settings' })).toBeVisible();
  await app.close();
});

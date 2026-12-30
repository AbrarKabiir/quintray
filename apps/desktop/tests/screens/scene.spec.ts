import type { Page } from '@playwright/test';
import { expect, look, test } from './look';

const house = (page: Page) =>
  page.evaluate(() => {
    const { house } = Reflect.get(window, 'quintray') as typeof import('../../src/stats').stats;
    return { ...house, rests: house.frames > 0 && !house.asked && !house.moving };
  });
/** Waits for the house, because it draws a moment after the panel has changed. */
const deskOf = (page: Page) =>
  expect.poll(async () => {
    const { rests, desk } = await house(page);
    return rests ? desk : null;
  });

async function drop(page: Page, names: string[], query = ''): Promise<void> {
  await page.goto(`/?by-hand&microsoft=yes&${query}`);
  await expect(page.getByRole('heading', { level: 2 })).toHaveText('Bring something in');
  await page.evaluate((all) => window.standIn.dropPapers(...all), names);
  await expect(page.locator('.offers')).toBeVisible();
}
const want = (page: Page, name: string) => page.getByRole('radio', { name, exact: true }).click();
const work = async (page: Page) => {
  await page.locator('.panel .main').click();
  await page.evaluate(() => window.standIn.finish());
};
const THREE = ['cover.pdf', 'lab-report.pdf', 'appendix.pdf'];

test('the desk shows the real papers, and blank ones while there are none', async ({ page }) => {
  await page.goto('/?by-hand&microsoft=yes');
  await page.getByRole('button', { name: 'Documents', exact: true }).click();
  await deskOf(page).toMatchObject({ papers: ['', ''] });
  await page.evaluate(() => window.standIn.dropPapers('lab-report.pdf'));
  await expect(page.locator('.offers')).toBeVisible();
  await deskOf(page).toMatchObject({ papers: ['PDF lab-report'] });
  await work(page);
  await expect(page.locator('.report')).toBeVisible();
  await deskOf(page).toMatchObject({ papers: ['PDF lab-report', 'DOCX lab-report'] });
});

for (const season of ['winter', 'summer']) {
  test(`three PDFs become one in ${season}`, async ({ page }) => {
    await drop(page, THREE, `season=${season}`);
    await deskOf(page).toEqual({
      papers: ['PDF cover', 'PDF lab-report', 'PDF appendix'],
      bound: false,
      open: false,
    });
    await look(page, `scene-to-join-${season}`);
    await work(page);
    await expect(page.getByRole('heading', { level: 2 })).toHaveText('Your PDF is ready');
    await deskOf(page).toMatchObject({ bound: true });
    await look(page, `scene-joined-${season}`);
  });
}

test('the scanner opens for a scan, and closes again', async ({ page }) => {
  await drop(page, ['scan-03.pdf']);
  await want(page, 'Read a scan');
  await deskOf(page).toMatchObject({ papers: ['SCAN scan-03'], open: true });
  await work(page);
  await expect(page.locator('.reading')).toBeVisible();
  await deskOf(page).toMatchObject({ papers: ['SCAN scan-03', expect.stringMatching(/^TEXT/)] });
  await look(page, 'scene-scan');
  await page.getByRole('button', { name: 'Do something else' }).click();
  await want(page, 'Split');
  await deskOf(page).toMatchObject({ open: false });
});

test('what moves stays within the budget, and comes to rest', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await drop(page, THREE);
  await page.evaluate(() => {
    const { house } = Reflect.get(window, 'quintray') as typeof import('../../src/stats').stats;
    const most = { calls: 0, triangles: 0 };
    Object.assign(window, { most });
    const watch = () => {
      most.calls = Math.max(most.calls, house.calls);
      most.triangles = Math.max(most.triangles, house.triangles);
      requestAnimationFrame(watch);
    };
    watch();
  });
  await work(page);
  await page.getByRole('button', { name: 'Do something else' }).click();
  await want(page, 'Read a scan');
  await deskOf(page).toMatchObject({ open: true });
  const most = (await page.evaluate(() => Reflect.get(window, 'most'))) as {
    calls: number;
    triangles: number;
  };
  expect(most.calls).toBeGreaterThan(20);
  expect(most.calls).toBeLessThanOrEqual(100);
  expect(most.triangles).toBeLessThanOrEqual(100_000);
  const { frames } = await house(page);
  await page.waitForTimeout(600);
  expect((await house(page)).frames).toBe(frames);
});

import type { Page } from '@playwright/test';
import { expect, look, open, SIZES, test } from './look';

const saved = (page: Page) =>
  page.evaluate(() => window.standIn.calls.findLast(([name]) => name === 'save')?.[1]);

async function settings(page: Page, query = ''): Promise<void> {
  await open(page, query);
  await page.getByRole('button', { name: 'Settings' }).click();
  await expect(page.getByRole('heading', { level: 2 })).toHaveText('Settings');
  await expect(page.locator('.panel')).toContainText('ImageMagick 7.1.2');
}

for (const season of ['winter', 'summer']) {
  test(`settings in ${season} look as they did`, async ({ page }) => {
    await settings(page, `sound&season=${season}`);
    await look(page, `settings-${season}`);
  });
}

for (const season of ['winter', 'summer']) {
  test(`the lower end of the settings in ${season} looks as it did`, async ({ page }) => {
    await page.setViewportSize(SIZES.small);
    await settings(page, `season=${season}`);
    await page.locator('.panel .scroll').evaluate((it) => it.scrollTo(0, it.scrollHeight));
    await look(page, `settings-end-${season}`);
  });
}

test('settings with a folder in the smallest window look as they did', async ({ page }) => {
  await page.setViewportSize(SIZES.small);
  await settings(page, 'folder=D:\\A folder with quite a long name\\New files');
  await look(page, 'settings-small');
});

test('new files go next to the original, or into one folder', async ({ page }) => {
  await settings(page);
  const next = page.getByRole('radio', { name: 'Next to the original' });
  const one = page.getByRole('radio', { name: 'In one folder' });
  await expect(next).toBeChecked();
  await one.click();
  await expect(one).toBeChecked();
  await expect(page.locator('.panel')).toContainText('D:\\New files');
  expect(await saved(page)).toMatchObject({ folder: 'D:\\New files' });
  await page.getByRole('button', { name: 'Choose another folder' }).click();
  await next.click();
  expect(await saved(page)).toMatchObject({ folder: null });

  await one.click();
  await page.getByRole('button', { name: 'Back to Convert' }).click();
  await page.evaluate(() => window.standIn.drop('a.heic'));
  await page.getByRole('button', { name: 'Convert it' }).click();
  const [, wishes] = await page.evaluate(
    () => window.standIn.calls.find(([name]) => name === 'convert') as [string, unknown[]],
  );
  expect(wishes).toMatchObject([{ folder: 'D:\\New files' }]);
});

test('no folder chosen means nothing changed', async ({ page }) => {
  await settings(page, 'no-folder');
  await page.getByRole('radio', { name: 'In one folder' }).click();
  await expect(page.getByRole('radio', { name: 'Next to the original' })).toBeChecked();
  expect(await saved(page)).toBeUndefined();
});

test('the season is the same choice as in the header, and it is kept', async ({ page }) => {
  await settings(page);
  await page.getByRole('radio', { name: 'Summer' }).click();
  await expect(page.getByRole('button', { name: 'Summer' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  expect(await saved(page)).toMatchObject({ season: 'summer' });
  await page.getByRole('button', { name: 'Winter' }).click();
  await expect(page.getByRole('radio', { name: 'Winter' })).toBeChecked();
  expect(await saved(page)).toMatchObject({ season: 'winter' });
});

test('a choice that cannot be saved still counts, and that is said', async ({ page }) => {
  await settings(page, 'broken');
  await page.getByRole('radio', { name: 'Summer' }).click();
  await expect(page.locator('.app')).toHaveClass(/\bsummer\b/);
  await expect(page.locator('.panel')).toContainText(
    'Windows did not let Quintray save this, so it only counts until you close the window.',
  );
});

test('engines and licences are named, with the way to their text', async ({ page }) => {
  await settings(page);
  const row = (name: string) => page.getByRole('listitem').filter({ hasText: name });
  await expect(row('FFmpeg 9.1')).toContainText('GPL');
  await expect(row('ImageMagick 7.1.2')).toContainText('ImageMagick licence');
  await expect(page.locator('.panel')).toContainText('Intel Quick Sync');
  await page.getByRole('button', { name: 'Show the licences' }).click();
  expect(await page.evaluate(() => window.standIn.calls)).toEqual([['showLicences']]);
});

test('a folder that is gone can be replaced right in the row', async ({ page }) => {
  await open(page, 'folder=E:\\Gone');
  await page.evaluate(() => window.standIn.drop('a.heic'));
  await page.getByRole('button', { name: 'Convert it' }).click();
  await page.evaluate(() =>
    window.standIn.say('a.heic', {
      is: 'failed',
      reason: 'The folder E:\\Gone is not there.',
      next: 'other-folder',
      log: '',
    }),
  );
  await page.getByRole('button', { name: 'Save elsewhere' }).click();
  await expect(page.getByRole('listitem')).toContainText('Waiting for its turn');
  expect(await saved(page)).toMatchObject({ folder: 'D:\\New files' });
  const last = await page.evaluate(() => window.standIn.calls.at(-1));
  expect(last).toMatchObject(['convert', [{ folder: 'D:\\New files' }]]);
});

test('a yes to Microsoft Office can be taken back', async ({ page }) => {
  await settings(page, 'microsoft=yes');
  const office = page.getByRole('switch', { name: /Use Microsoft Office/ });
  await expect(office).toBeChecked();
  await office.click();
  await expect(office).not.toBeChecked();
  expect(await saved(page)).toMatchObject({ microsoft: false });
});

test('without Microsoft Office there is nothing to switch', async ({ page }) => {
  await settings(page, 'office=libre');
  await expect(page.locator('.engines')).toContainText('LibreOffice');
  await expect(page.getByRole('switch')).toHaveCount(1);
});

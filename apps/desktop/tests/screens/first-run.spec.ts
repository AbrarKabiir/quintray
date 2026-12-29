import { expect, look, open, SIZES, test } from './look';

const title = 'Come in';

for (const season of ['winter', 'summer']) {
  test(`the first start in ${season} looks as it did`, async ({ page }) => {
    await open(page, `first-run&season=${season}`);
    await expect(page.getByRole('heading', { level: 2 })).toHaveText(title);
    await expect(page.getByText('FFmpeg 9.1')).toBeVisible();
    await look(page, `first-run-${season}`);
  });
}

test('it fits into the smallest window', async ({ page }) => {
  await page.setViewportSize(SIZES.small);
  await open(page, 'first-run');
  await expect(page.getByText('Intel Quick Sync')).toBeVisible();
  await look(page, 'first-run-small');
});

test('one sentence, the engines, one button, and it never comes back', async ({ page }) => {
  await open(page, 'first-run');
  await expect(page.getByRole('heading', { level: 2 })).toHaveText(title);
  await expect(page.getByRole('listitem').filter({ hasText: 'ImageMagick' })).toContainText(
    'for pictures',
  );
  await expect(page.locator('.panel button')).toHaveText(['Bring something in']);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('button', { name: 'Choose files' })).toBeVisible();
  const saved = await page.evaluate(() => window.standIn.calls.filter(([name]) => name === 'save'));
  expect(saved.at(-1)?.[1]).toMatchObject({ welcomed: true });
});

test('files can be dropped right away', async ({ page }) => {
  await open(page, 'first-run');
  await expect(page.getByRole('heading', { level: 2 })).toHaveText(title);
  await page.evaluate(() => window.standIn.drop('a.heic'));
  await expect(page.getByRole('heading', { level: 2 })).toHaveText('1 file to convert');
});

test('a missing engine is named at once, with a way on', async ({ page }) => {
  await open(page, 'first-run&missing=ffmpeg');
  const row = page.getByRole('listitem').filter({ hasText: 'FFmpeg' });
  await expect(row).toContainText('Missing');
  await row.getByRole('button', { name: 'What to do' }).click();
  await expect(page.getByRole('heading', { level: 2 })).toHaveText('FFmpeg is missing');
});

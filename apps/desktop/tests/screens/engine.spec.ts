import type { Page } from '@playwright/test';
import { expect, look, open, test } from './look';

const title = (page: Page) => page.getByRole('heading', { level: 2 });

/** A video fails, because its engine is gone. */
async function fail(page: Page, query: string): Promise<void> {
  await open(page, query);
  await page.evaluate(() => window.standIn.drop('lecture-07.mkv'));
  await page.getByRole('button', { name: 'Convert it' }).click();
  await page.evaluate(() =>
    window.standIn.say('lecture-07.mkv', {
      is: 'failed',
      reason: 'FFmpeg is missing or does not start.',
      next: 'engine',
      log: '',
    }),
  );
  await page.getByRole('button', { name: 'What to do' }).click();
}

for (const season of ['winter', 'summer']) {
  test(`a missing engine in ${season} looks as it did`, async ({ page }) => {
    await fail(page, `missing=ffmpeg&season=${season}`);
    await expect(title(page)).toHaveText('FFmpeg is missing');
    await look(page, `engine-${season}`);
  });
}

test('it says what the engine is for, how to get it and what still works', async ({ page }) => {
  await fail(page, 'missing=ffmpeg');
  const panel = page.locator('.panel');
  await expect(panel).toContainText('for videos and sound');
  await expect(panel).toContainText('install Quintray again');
  await expect(panel).toContainText('Your settings and your past jobs stay');
  await expect(panel).toContainText('Pictures still work.');
  await page.getByRole('button', { name: 'Look again' }).click();
  await expect(page.locator('.panel .intro')).toContainText('Still not there.');
});

test('when both are gone, it does not promise anything', async ({ page }) => {
  await fail(page, 'missing=ffmpeg,imagemagick');
  await expect(title(page)).toHaveText('FFmpeg and ImageMagick are missing');
  await expect(page.locator('.panel')).toContainText('Nothing can be converted until then.');
});

test('when it is back, the file can be tried again', async ({ page }) => {
  await fail(page, 'missing=ffmpeg');
  await expect(title(page)).toHaveText('FFmpeg is missing');
  await page.evaluate(() => window.standIn.repair());
  await page.getByRole('button', { name: 'Look again' }).click();
  await expect(page.getByRole('button', { name: 'Try again' })).toBeVisible();
});

test('Esc and "Back" lead back to the files', async ({ page }) => {
  await fail(page, 'missing=ffmpeg');
  await page.keyboard.press('Escape');
  await expect(title(page)).toHaveText('Your file is not ready');
  await page.getByRole('button', { name: 'What to do' }).click();
  await page.getByRole('button', { name: 'Back' }).click();
  await expect(title(page)).toHaveText('Your file is not ready');
});

const LEFT = {
  imagemagick: 'Videos and sound still work. So do most things with PDFs.',
  tesseract: 'Everything else still works.',
  'pdfium,qpdf': 'Photos, videos and sound still work.',
  'ffmpeg,imagemagick': 'Nothing can be converted until then. Most things with PDFs still work.',
};
for (const [ids, words] of Object.entries(LEFT)) {
  test(`without ${ids} it says what is left`, async ({ page }) => {
    await fail(page, `missing=${ids}`);
    await expect(page.locator('.panel')).toContainText(words);
  });
}

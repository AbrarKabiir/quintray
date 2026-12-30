import type { Page } from '@playwright/test';
import { expect, look, SIZES, test } from './look';

const SCAN = 'scan-03.pdf';
const main = (page: Page) => page.locator('.panel .main');
const title = (page: Page) => page.getByRole('heading', { level: 2 });
const asked = (page: Page, what: string) =>
  page.evaluate((w) => window.standIn.calls.filter(([name]) => name === w), what);

async function read(page: Page, query = '', name = SCAN): Promise<void> {
  await page.goto(`/?by-hand&${query}`);
  await expect(title(page)).toHaveText('Bring something in');
  await page.evaluate((one) => window.standIn.dropPapers(one), name);
  await page.getByRole('radio', { name: 'Read a scan' }).click();
  await main(page).click();
  await expect(title(page)).toHaveText('Reading');
  await page.evaluate(() => window.standIn.finish());
  await expect(title(page)).toHaveText('Your scan, as text');
}

for (const season of ['winter', 'summer']) {
  test(`the text of a scan in ${season} looks as it did`, async ({ page }) => {
    await read(page, `season=${season}`);
    await look(page, `scan-text-${season}`);
  });

  test(`the copied text in ${season} looks as it did`, async ({ page }) => {
    await read(page, `season=${season}`);
    await main(page).click();
    await expect(main(page)).toHaveText('Copied');
    await look(page, `scan-copied-${season}`);
  });
}

test('the text in the smallest window looks as it did', async ({ page }) => {
  await page.setViewportSize(SIZES.small);
  await read(page);
  await page.getByRole('button', { name: 'Next unclear word' }).click();
  await expect(page.locator('mark.here')).toBeInViewport({ ratio: 1 });
  await look(page, 'scan-small');
});

test('unclear words are marked, for eyes and for ears', async ({ page }) => {
  await read(page);
  await expect(page.locator('.reading mark')).toHaveText(['ordcr (unclear)', 'l00 (unclear)']);
  await expect(page.locator('.rows')).toContainText('2 of 52 words are unclear.');
  await expect(page.getByRole('region', { name: 'Page 2' })).toContainText('How many leaves');
  const next = page.getByRole('button', { name: 'Next unclear word' });
  await next.click();
  await expect(page.locator('mark.here')).toContainText('ordcr');
  await next.click();
  await expect(page.locator('mark.here')).toContainText('l00');
  await next.click();
  await expect(page.locator('mark.here')).toContainText('ordcr');
});

test('the text is copied with its lines, and that is said', async ({ page }) => {
  await read(page);
  await main(page).click();
  const [[, text]] = (await asked(page, 'copyText')) as [[string, string]];
  expect(text).toContain('walk the leaves in ordcr without\r\ngoing back up the tree.\r\n');
  expect(text).not.toContain('unclear');
  await expect(page.locator('.panel [role=status]')).toHaveText('Copied');
  await page.getByRole('button', { name: 'Do something else' }).click();
  await expect(title(page)).toHaveText('What does your PDF need?');
});

test('when Windows does not let it, the file is still there', async ({ page }) => {
  await read(page, 'no-clipboard');
  await main(page).click();
  await expect(page.locator('.left-out')).toHaveText(
    'Windows did not let Quintray copy it. The words are in the file too.',
  );
  await expect(main(page)).toHaveText('Copy the text');
});

test('a scan that stays a PDF says so', async ({ page }) => {
  await page.goto('/?by-hand');
  await expect(title(page)).toHaveText('Bring something in');
  await page.evaluate((one) => window.standIn.dropPapers(one), SCAN);
  await page.getByRole('switch', { name: 'Keep it a PDF' }).click();
  await main(page).click();
  await page.evaluate(() => window.standIn.finish());
  await expect(title(page)).toHaveText('Your scan can be searched now');
  await expect(page.locator('.rows')).toContainText('scan-03 with text');
});

test('a mouse can select a part of the text', async ({ page }) => {
  await read(page);
  await page.locator('.reading p').first().click({ clickCount: 3 });
  expect(await page.evaluate(() => String(getSelection()))).toContain('B+ tree');
});

import type { Page } from '@playwright/test';
import { SEASONS, type Season } from '../../src/scene/seasons';
import { expect, look, test } from './look';

const button = (page: Page, name: string | RegExp) =>
  page.locator('.panel').getByRole('button', { name });
const title = (page: Page) => page.getByRole('heading', { level: 2 });
const sheet = (page: Page) => page.locator('.found-sheet');

/** Asks for a word and goes to one of the sentences. */
async function see(page: Page, asked: string, sentence: string | RegExp, season = 'winter') {
  await page.goto(`/?by-hand&season=${season}`);
  await page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
  await page.getByLabel('Search your files').fill(asked);
  await button(page, sentence).click();
}

for (const season of SEASONS as readonly Season[]) {
  test(`a page of a PDF in ${season} looks as it did`, async ({ page }) => {
    await see(page, 'deadlock', /Deadlock needs four/, season);
    await expect(title(page)).toHaveText('lecture-04.pdf');
    await expect(page.locator('.panel .intro')).toHaveText('Page 18');
    await expect(sheet(page).locator('i')).toHaveCount(2);
    await look(page, `found-page-${season}`);
  });
}

test('the page begins at the words, and the arrow keys move it', async ({ page }) => {
  await see(page, 'deadlock', /Deadlock needs four/);
  const mark = sheet(page).locator('i').first();
  await expect(mark).toBeInViewport();
  const at = () => sheet(page).evaluate((it) => it.scrollTop);
  await expect.poll(at).toBeGreaterThan(50);
  const before = await at();
  await sheet(page).focus();
  await page.keyboard.press('ArrowUp');
  await expect.poll(at).toBeLessThan(before);
  // Who cannot see the picture reads the words.
  await page.getByText('Read it as text').click();
  await expect(page.locator('.found-words mark').first()).toHaveText('Deadlock');
});

test('code shows the lines around it', async ({ page }) => {
  await see(page, 'fork', /always pick the lower/);
  await expect(page.locator('.panel .intro')).toHaveText('Line 42');
  await expect(page.locator('.found-words mark')).toHaveText(['fork', 'Fork', 'Fork']);
  await expect(sheet(page)).toHaveCount(0);
  await look(page, 'found-code');
});

test('a photo stands above its words', async ({ page }) => {
  await see(page, 'leaves', /B\+ tree/);
  await expect(title(page)).toHaveText('whiteboard.jpg');
  await expect(sheet(page).locator('img')).toBeVisible();
  await expect(page.locator('.found-words mark')).toHaveCount(2);
  await look(page, 'found-photo');
});

test('in the smallest window it can still be read', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 640 });
  await see(page, 'deadlock', /Deadlock needs four/);
  await expect(sheet(page).locator('i').first()).toBeInViewport();
  await look(page, 'found-page-small');
});

test('Esc and Back lead to the same results', async ({ page }) => {
  await see(page, 'deadlock', /Deadlock needs four/);
  await expect(title(page)).toHaveText('lecture-04.pdf');
  await page.keyboard.press('Escape');
  await expect(page.getByLabel('Search your files')).toHaveValue('deadlock');
  await expect(page.locator('.hits > li')).toHaveCount(4);
  await button(page, /banker’s algorithm/).click();
  await expect(title(page)).toHaveText('os-week-5.pptx');
  await button(page, 'Back').click();
  await expect(page.locator('.hits > li')).toHaveCount(4);
});

test('Enter shows the best place, and from there the file opens', async ({ page }) => {
  await page.goto('/?by-hand');
  await page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
  await page.getByLabel('Search your files').fill('deadlock');
  await expect(page.locator('.hits > li')).toHaveCount(4);
  await page.keyboard.press('Enter');
  await expect(title(page)).toHaveText('lecture-04.pdf');
  await expect(button(page, 'Open the file')).toBeFocused();
  await page.keyboard.press('Enter');
  const opened = () =>
    page.evaluate(() => window.standIn.calls.filter(([name]) => name === 'openFound'));
  await expect.poll(opened).toHaveLength(1);
});

test('a file that is gone says so', async ({ page }) => {
  await see(page, 'midterm', /is paging in the midterm/);
  await expect(page.getByRole('alert')).toContainText('It is not there any more');
  await look(page, 'found-gone');
});

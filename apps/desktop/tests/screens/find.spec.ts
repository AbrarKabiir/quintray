import type { Page } from '@playwright/test';
import { expect, look, open, SIZES, test } from './look';

const field = (page: Page) => page.getByLabel('Search your files');
const hits = (page: Page) => page.locator('.hits > li');
const button = (page: Page, name: string | RegExp) =>
  page.getByRole('button', { name, exact: typeof name === 'string' });
const calls = (page: Page, of: string) =>
  page.evaluate((of) => window.standIn.calls.filter(([name]) => name === of), of);
const heard = (page: Page) => page.locator('.panel [role=status]');

async function find(page: Page, asked = '', query = ''): Promise<void> {
  await open(page, query);
  await page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
  await field(page).fill(asked);
  if (asked) await expect(hits(page).or(page.locator('.nothing-says')).first()).toBeVisible();
}

for (const season of ['winter', 'summer']) {
  test(`an empty field in ${season} looks as it did`, async ({ page }) => {
    await find(page, '', `season=${season}`);
    await look(page, `find-empty-${season}`);
  });

  test(`results in ${season} look as they did`, async ({ page }) => {
    await find(page, 'deadlock', `season=${season}`);
    await look(page, `find-results-${season}`);
  });

  test(`nothing found in ${season} looks as it did`, async ({ page }) => {
    await find(page, 'dedlock', `season=${season}`);
    await look(page, `find-nothing-${season}`);
  });
}

for (const size of ['small', 'large'] as const) {
  test(`many results in the ${size} window look as they did`, async ({ page }) => {
    await page.setViewportSize(SIZES[size]);
    await find(page, 'many');
    await look(page, `find-many-${size}`);
  });
}

test('the words are marked, and the place is named', async ({ page }) => {
  await find(page, 'deadlock four');
  await expect(hits(page)).toHaveCount(1);
  await expect(hits(page)).toContainText('Page 18');
  await expect(hits(page).locator('mark')).toHaveText(['Deadlock', 'four']);
  await expect(heard(page)).toHaveText('1 file with “deadlock four”');
  // Bangla too, with its vowel signs.
  await field(page).fill('ডেডলক');
  await expect(hits(page).locator('mark')).toHaveText(['ডেডলক']);
});

test('more places of the same file open below it', async ({ page }) => {
  await find(page, 'deadlock');
  const first = hits(page).first();
  await expect(first.locator('.says')).toHaveCount(1);
  await first.getByRole('button', { name: '2 more in this file' }).click();
  await expect(first).toContainText('Page 21');
  await expect(first.locator('.says')).toHaveCount(3);
  await first.getByRole('button', { name: 'Only the best place' }).click();
  await expect(first.locator('.says')).toHaveCount(1);
});

test('more files come when somebody asks', async ({ page }) => {
  await find(page, 'many');
  await expect(hits(page)).toHaveCount(12);
  await expect(heard(page)).toHaveText('More than 12 files with “many”');
  await button(page, 'Show more files').click();
  await expect(hits(page)).toHaveCount(36);
  // Another question starts from the beginning.
  await field(page).fill('deadlock');
  await field(page).fill('many');
  await expect(hits(page)).toHaveCount(12);
});

test('nothing found has a suggestion that works', async ({ page }) => {
  await find(page, 'dedlock');
  await expect(page.getByRole('heading', { name: 'Nothing says “dedlock”' })).toBeVisible();
  await button(page, 'deadlock').click();
  await expect(field(page)).toHaveValue('deadlock');
  await expect(hits(page).first()).toBeVisible();
  // Words that are never together.
  await field(page).fill('fork banker');
  await expect(button(page, 'banker in 1 file')).toBeVisible();
  await button(page, 'fork in 1 file').click();
  await expect(hits(page)).toHaveCount(1);
});

test('a file opens, and one that would run shows its folder', async ({ page }) => {
  await find(page, 'fork');
  await button(page, 'Open Philosophers.java').click();
  await expect(page.locator('.left-out')).toContainText('would run it, so you see its folder');
  expect(await calls(page, 'openFound')).toEqual([
    ['openFound', 'C:\\Users\\Sam\\Documents\\OS\\Philosophers.java'],
  ]);
});

test('a file that is gone says so in its row', async ({ page }) => {
  await find(page, 'midterm');
  await button(page, 'Open study-group.txt').click();
  await expect(hits(page)).toContainText('It is not there any more.');
  await expect(button(page, 'Open study-group.txt')).toHaveCount(0);
});

test('an index that cannot be read says so', async ({ page }) => {
  await open(page, 'no-index');
  await page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
  await field(page).fill('deadlock');
  await expect(page.locator('.panel [role=alert]')).toContainText('The index could not be read.');
});

test('the Ctrl K box searches too', async ({ page }) => {
  await open(page);
  await page.keyboard.press('Control+k');
  const ask = page.getByRole('combobox');
  await ask.fill('find deadlock');
  await expect(page.getByRole('option').first()).toContainText('Find “deadlock” in your files');
  await ask.press('Enter');
  await expect(field(page)).toHaveValue('deadlock');
  await expect(field(page)).toBeFocused();
  await expect(hits(page).first()).toBeVisible();
  await page.keyboard.press('Control+k');
  await ask.fill('search banker safe');
  await ask.press('Enter');
  await expect(hits(page)).toHaveCount(1);
});

test('the whole room works without a mouse', async ({ page }) => {
  await open(page);
  await page.getByRole('navigation').getByRole('button', { name: 'Find' }).focus();
  await page.keyboard.press('Enter');
  await field(page).focus();
  await page.keyboard.type('deadlock');
  await expect(hits(page).first()).toBeVisible();
  await page.keyboard.press('Tab');
  await expect(button(page, 'Open lecture-04.pdf')).toBeFocused();
  await page.keyboard.press('Enter');
  expect(await calls(page, 'openFound')).toHaveLength(1);
});

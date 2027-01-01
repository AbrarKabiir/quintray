import type { Page } from '@playwright/test';
import { expect, look, open, SIZES, test } from './look';

const title = (page: Page) => page.getByRole('heading', { level: 2 });
const button = (page: Page, name: string | RegExp) =>
  page.getByRole('button', { name, exact: typeof name === 'string' });
const row = (page: Page, name: string) =>
  page.locator('.places-to-look > li').filter({ has: page.getByTitle(name, { exact: true }) });
const calls = (page: Page, of: string) =>
  page.evaluate((of) => window.standIn.calls.filter(([name]) => name === of), of);
const heard = (page: Page) => page.locator('.panel [role=status]');

async function find(page: Page, query = ''): Promise<void> {
  await open(page, query);
  await page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
  await expect(title(page)).toHaveText('Search everything you saved');
}

async function folders(page: Page, query = ''): Promise<void> {
  await find(page, query);
  await button(page, 'Where Quintray looks').click();
  await expect(title(page)).toHaveText('Where Quintray looks');
}

for (const season of ['winter', 'summer']) {
  test(`the first time in ${season} looks as it did`, async ({ page }) => {
    await find(page, `folders=none&season=${season}`);
    await look(page, `find-first-${season}`);
  });

  test(`the folders in ${season} look as they did`, async ({ page }) => {
    await folders(page, `season=${season}`);
    await look(page, `find-folders-${season}`);
  });
}

for (const size of ['small', 'large'] as const) {
  test(`what is left out, in the ${size} window, looks as it did`, async ({ page }) => {
    await page.setViewportSize(SIZES[size]);
    await folders(page);
    await page.getByText('3 left out').click();
    await expect(page.getByText('It needs a password.')).toBeVisible();
    await look(page, `find-left-out-${size}`);
  });
}

test('the lower end of the folders looks as it did', async ({ page }) => {
  await folders(page);
  await page.getByText('How to export a chat').click();
  await button(page, 'Forget everything').click();
  await page.locator('.panel .scroll').evaluate((it) => it.scrollTo(0, it.scrollHeight));
  await look(page, 'find-folders-end');
});

test('the first folder opens the search', async ({ page }) => {
  await find(page, 'folders=none');
  // Before anybody chooses, it says what will be kept.
  await expect(page.getByText('The list is not encrypted.')).toBeVisible();
  await button(page, 'Choose a folder').click();
  await expect(page.getByLabel('Search your files')).toBeFocused();
  await expect(page.locator('.panel .left-out').first()).toHaveText('Lectures added.');
  expect(await calls(page, 'addFolders')).toHaveLength(1);
});

test('a folder that is dropped in the library is searched from now on', async ({ page }) => {
  await find(page, 'folders=none');
  await page.evaluate(() => window.standIn.dropPapers('Algorithms', 'chat.txt'));
  await expect(page.locator('.panel .left-out').first()).toHaveText(
    'Algorithms and chat.txt added.',
  );
  // It is not converted, and the room stays.
  await expect(title(page)).toHaveText('Search everything you saved');
  // The same once more has a reason.
  await page.evaluate(() => window.standIn.dropPapers('Algorithms'));
  await expect(page.locator('.panel .left-out').first()).toHaveText(
    'This one is searched already.',
  );
});

test('photos are read where somebody wants it', async ({ page }) => {
  await folders(page, 'folders=one');
  await expect(page.getByText('Photos and scans are written in')).toHaveCount(0);
  const photos = page.getByRole('switch', { name: /^Read photos and scans/ });
  await expect(photos).toContainText('38 photos and scans in here. Each takes a few seconds.');
  await photos.click();
  await expect(photos).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByLabel('English')).toBeDisabled();
  await page.getByLabel('Bangla').check();
  expect(await calls(page, 'photosAreIn')).toEqual([['photosAreIn', ['eng', 'ben']]]);
  await expect(page.getByLabel('English')).toBeEnabled();
});

test('a chat that leaves the month open asks once', async ({ page }) => {
  await folders(page);
  const april = page.getByLabel('3 April');
  await expect(april).not.toBeChecked();
  await april.check();
  expect(await calls(page, 'dayFirst')).toEqual([['dayFirst', true]]);
  await expect(april).toBeChecked();
});

test('a folder can be taken out', async ({ page }) => {
  await folders(page);
  await expect(row(page, 'Backup of the old laptop')).toContainText('Not there now.');
  await button(page, 'Take out Networks').click();
  await expect(row(page, 'Networks')).toHaveCount(0);
  // The next one has the focus, so nobody has to start at the top again.
  await expect(button(page, 'Take out Backup of the old laptop')).toBeFocused();
});

test('everything can be forgotten, after a question', async ({ page }) => {
  await folders(page);
  await button(page, 'Forget everything').click();
  await expect(button(page, 'Keep it')).toBeFocused();
  await button(page, 'Keep it').click();
  await expect(button(page, 'Forget everything')).toBeFocused();
  expect(await calls(page, 'forgetEverything')).toEqual([]);
  await button(page, 'Forget everything').click();
  await button(page, 'Forget everything').click();
  await expect(button(page, 'Choose a folder')).toBeVisible();
  await expect(page.locator('.left-out').first()).toHaveText(
    'Forgotten. Your files are where they were.',
  );
  await expect(heard(page)).toHaveText('Forgotten. Your files are where they were.');
});

test('a list that cannot be saved says so, and stays', async ({ page }) => {
  await folders(page, 'broken');
  await button(page, 'Take out Networks').click();
  await expect(page.locator('.panel [role=alert]')).toContainText('the drive is full');
  await expect(row(page, 'Networks')).toHaveCount(1);
});

test('Escape leads back to the search', async ({ page }) => {
  await folders(page);
  await page.keyboard.press('Escape');
  await expect(title(page)).toHaveText('Search everything you saved');
});

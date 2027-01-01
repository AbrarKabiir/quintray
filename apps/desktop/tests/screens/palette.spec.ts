import type { Page } from '@playwright/test';
import { expect, look, SIZES, test } from './look';

const box = (page: Page) => page.getByRole('dialog', { name: 'Do something' });
const field = (page: Page) => page.getByRole('combobox', { name: 'What do you want to do?' });
const options = (page: Page) => page.getByRole('option');
const chosen = (page: Page) => page.getByRole('option', { selected: true });

test.beforeEach(async ({ page }) => {
  await page.goto('/?by-hand');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Convert');
});

async function ask(page: Page, words = ''): Promise<void> {
  await page.keyboard.press('Control+k');
  await expect(field(page)).toBeFocused();
  await page.keyboard.type(words);
}

const STATES = { suggestions: '', filtered: 'mkv', nothing: 'bake a cake' };

for (const season of ['Winter', 'Summer']) {
  for (const [name, words] of Object.entries(STATES)) {
    test(`${name} in ${season} looks as it did`, async ({ page }) => {
      await page.getByRole('button', { name: season }).click();
      await ask(page, words);
      await look(page, `palette-${name}-${season}`.toLowerCase());
    });
  }
}

test('the smallest window has room for it', async ({ page }) => {
  await page.setViewportSize(SIZES.small);
  await ask(page);
  await expect(options(page).last()).toBeInViewport({ ratio: 1 });
  await look(page, 'palette-small');
});

test('it opens with its button and closes with Esc, a click outside or Ctrl K', async ({
  page,
}) => {
  const button = page.getByRole('button', { name: 'Do something' });
  await button.click();
  await expect(field(page)).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(box(page)).toHaveCount(0);
  // The focus goes back to where it came from.
  await expect(button).toBeFocused();
  await page.keyboard.press('Control+k');
  await page.mouse.click(20, 800);
  await expect(box(page)).toHaveCount(0);
  await page.keyboard.press('Control+k');
  await expect(box(page)).toBeVisible();
  await page.keyboard.press('Control+k');
  await expect(box(page)).toHaveCount(0);
});

test('arrow keys choose, and the ends are joined', async ({ page }) => {
  await ask(page);
  await expect(chosen(page)).toContainText('Convert photos to JPG');
  await page.keyboard.press('ArrowDown');
  await expect(chosen(page)).toContainText('Convert videos to MP4');
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('ArrowUp');
  await expect(options(page).last()).toHaveAttribute('aria-selected', 'true');
  const active = await field(page).getAttribute('aria-activedescendant');
  await expect(chosen(page)).toHaveAttribute('id', active ?? '');
  // New words start at the best match again.
  await page.keyboard.type('gif');
  await expect(chosen(page)).toContainText('Make a GIF from a video');
});

test('"mkv to webm" asks for the files and makes that their choice', async ({ page }) => {
  await ask(page, 'mkv to webm');
  await page.keyboard.press('Enter');
  await expect(box(page)).toHaveCount(0);
  await expect(page.getByLabel('Convert lecture-07.mkv to')).toHaveValue('webm');
  await expect(page.getByLabel('Convert old-camera.avi to')).toHaveValue('webm');
  await expect(page.getByLabel('Convert IMG_2041.heic to')).toHaveValue('jpg');
});

test('files that wait already get the choice, and no dialog comes', async ({ page }) => {
  await page.evaluate(() => window.standIn.drop('a.heic', 'b.png'));
  await expect(page.getByRole('listitem')).toHaveCount(2);
  await ask(page, 'photos to webp');
  await page.keyboard.press('Enter');
  await expect(page.getByLabel('Convert a.heic to')).toHaveValue('webp');
  await expect(page.getByLabel('Convert b.png to')).toHaveValue('webp');
  expect(await page.evaluate(() => window.standIn.calls)).toEqual([]);
});

test('a page of the attic opens from the box', async ({ page }) => {
  await ask(page, 'deadlines');
  await options(page).first().click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Study');
  await expect(page.getByRole('radio', { name: 'Deadlines' })).toBeChecked();
  await expect(page.getByRole('button', { name: 'Bring a newer calendar' })).toBeFocused();
});

test('it says how many things match', async ({ page }) => {
  await ask(page, 'bake a cake');
  await expect(box(page).getByRole('status')).toHaveText(/Nothing here does that/);
  await field(page).fill('gif');
  await expect(box(page).getByRole('status')).toHaveText('1 match');
});

test('files dropped on the open box are not lost', async ({ page }) => {
  await ask(page);
  await page.evaluate(() => window.standIn.drop('a.heic'));
  await expect(box(page)).toHaveCount(0);
  await expect(page.getByRole('listitem')).toHaveCount(1);
});

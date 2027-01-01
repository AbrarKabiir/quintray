import type { Page } from '@playwright/test';
import type { IndexNews } from '../../src/core/core';
import { expect, look, open, test } from './look';

const line = (page: Page) => page.locator('.index-line');
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true });
const tell = (page: Page, news: IndexNews) => page.evaluate((n) => window.standIn.index(n), news);
const calls = (page: Page, of: string) =>
  page.evaluate((of) => window.standIn.calls.filter(([name]) => name === of), of);
const field = (page: Page) => page.getByLabel('Search your files');

const working = { is: 'working', total: 1000, now: 'lecture-04.pdf', photos: false } as const;

async function find(page: Page, query = ''): Promise<void> {
  await open(page, query);
  await page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
  await expect(field(page)).toBeVisible();
}

for (const season of ['winter', 'summer']) {
  test(`reading in ${season} looks as it did`, async ({ page }) => {
    await find(page, `season=${season}`);
    await tell(page, { ...working, done: 119 });
    await expect(line(page)).toContainText('Reading file 120 of 1,000');
    await look(page, `find-reading-${season}`);
  });

  test(`waiting for the plug in ${season} looks as it did`, async ({ page }) => {
    await find(page, `season=${season}`);
    await tell(page, { is: 'waiting', why: 'battery' });
    await look(page, `find-battery-${season}`);
  });
}

test('it counts, and goes away when all is read', async ({ page }) => {
  await find(page);
  await expect(line(page)).toHaveCount(0);
  await tell(page, { ...working, done: 0 });
  const bar = page.getByRole('progressbar', { name: 'Reading your files' });
  await expect(bar).toHaveAttribute('aria-valuenow', '0');
  await tell(page, { ...working, done: 500, photos: true, now: 'whiteboard.jpg' });
  await expect(bar).toHaveAttribute('aria-valuenow', '50');
  await expect(line(page)).toContainText('Looking at photo 501 of 1,000');
  await tell(page, { is: 'rest' });
  await expect(line(page)).toHaveCount(0);
});

test('it can be paused and goes on, with the focus on the button', async ({ page }) => {
  await find(page);
  await tell(page, { ...working, done: 10 });
  await button(page, 'Pause').click();
  await expect(line(page)).toContainText('Reading is paused');
  await expect(button(page, 'Go on')).toBeFocused();
  await button(page, 'Go on').click();
  expect(await calls(page, 'pauseIndex')).toEqual([
    ['pauseIndex', true],
    ['pauseIndex', false],
  ]);
});

test('on battery the person decides, and it is remembered', async ({ page }) => {
  await find(page);
  await tell(page, { is: 'waiting', why: 'battery' });
  await button(page, 'Read anyway').click();
  const [, settings] = (await calls(page, 'save')).at(-1) ?? [];
  expect(settings).toMatchObject({ indexOnBattery: true });
  await button(page, 'Where Quintray looks').click();
  await expect(page.getByRole('switch', { name: /^Read on battery too/ })).toHaveAttribute(
    'aria-checked',
    'true',
  );
});

test('jobs come first, and there is nothing to press', async ({ page }) => {
  await find(page);
  await tell(page, { is: 'waiting', why: 'busy' });
  await expect(line(page)).toContainText('Your files come first');
  await expect(line(page).getByRole('button')).toHaveCount(0);
});

test('trouble has its reason, and can be tried again', async ({ page }) => {
  await find(page);
  await tell(page, { is: 'failed', reason: 'The drive is full.' });
  await expect(line(page)).toContainText('The drive is full.');
  await button(page, 'Try again').click();
  expect(await calls(page, 'lookAgain')).toHaveLength(1);
});

test('one can search while it reads, and what is new appears at the end', async ({ page }) => {
  await find(page);
  await tell(page, { ...working, done: 10 });
  await field(page).fill('xylophone');
  await expect(page.getByText('Not all files are read yet.')).toBeVisible();
  const before = (await calls(page, 'search')).length;
  await tell(page, { is: 'rest' });
  await expect.poll(async () => (await calls(page, 'search')).length).toBe(before + 1);
  await expect(page.getByText('Try fewer letters')).toBeVisible();
});

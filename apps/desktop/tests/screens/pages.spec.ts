import type { Page } from '@playwright/test';
import { expect, look, SIZES, test } from './look';

const REPORT = 'lab-report.pdf';
const main = (page: Page) => page.locator('.panel .main');
const title = (page: Page) => page.getByRole('heading', { level: 2 });
const print = (page: Page, number: number) =>
  page.getByRole('option', { name: new RegExp(`^Page ${number}(,|$)`) });
const hand = (page: Page, name: string) =>
  page.getByRole('toolbar').getByRole('button', { name, exact: true });

/** The pages in the order they lie now, by their number in the old PDF. */
const order = (page: Page) =>
  page
    .getByRole('option')
    .evaluateAll((all) => all.map((one) => Number((one as HTMLElement).dataset.page) + 1));
const chosen = (page: Page) =>
  page
    .locator('[role=option][aria-selected=true]')
    .evaluateAll((all) => all.map((one) => Number((one as HTMLElement).dataset.page) + 1));
const work = (page: Page) =>
  page.evaluate(
    () => window.standIn.calls.findLast(([name]) => name === 'work')?.[1] as unknown[] | undefined,
  );

async function open(page: Page, name = REPORT, query = ''): Promise<void> {
  await page.goto(`/?by-hand&${query}`);
  await expect(title(page)).toHaveText('Bring something in');
  await page.evaluate((one) => window.standIn.dropPapers(one), name);
  await page.getByRole('radio', { name: 'Pages' }).click();
  await expect(print(page, 1).locator('img')).toBeVisible();
}

/** Something of everything: chosen, turned, left out and moved. */
async function busyTable(page: Page): Promise<void> {
  await print(page, 2).click();
  await hand(page, 'Turn').click();
  await print(page, 5).click();
  await hand(page, 'Leave out').click();
  await print(page, 7).click();
  await hand(page, 'Move earlier').click();
}

for (const season of ['winter', 'summer']) {
  test(`the pages in ${season} look as they did`, async ({ page }) => {
    await open(page, REPORT, `season=${season}`);
    await busyTable(page);
    await expect(main(page)).toHaveText('Save the new PDF, 11 pages');
    await look(page, `pages-${season}`);
  });
}

test('the pages in the smallest window look as they did', async ({ page }) => {
  await page.setViewportSize(SIZES.small);
  await open(page);
  await print(page, 4).click();
  await look(page, 'pages-small');
});

test('the pages in the largest window and in one column look as they did', async ({ page }) => {
  await page.setViewportSize(SIZES.large);
  await open(page, 'appendix.pdf');
  await busyTable(page);
  await look(page, 'pages-large');
  await page.setViewportSize({ width: 500, height: 640 });
  await page.getByRole('toolbar').scrollIntoViewIfNeeded();
  await look(page, 'pages-one-column');
});

test('what was done to the pages is what is asked for', async ({ page }) => {
  await open(page);
  await expect(page.locator('.waits')).toHaveText('Move, turn or leave out a page first.');
  await busyTable(page);
  expect(await order(page)).toEqual([1, 2, 3, 4, 5, 7, 6, 8, 9, 10, 11, 12]);
  await main(page).click();
  const leaves = [1, 2, 3, 4, 7, 6, 8, 9, 10, 11, 12].map((number) => ({
    page: number - 1,
    turn: number === 2 ? 90 : 0,
  }));
  expect(await work(page)).toMatchObject([{ work: { does: 'arrange', leaves } }]);
});

test('a page can be put back, and all of them at once', async ({ page }) => {
  await open(page);
  await print(page, 5).click();
  await hand(page, 'Leave out').click();
  await expect(print(page, 5)).toHaveAccessibleName('Page 5, left out');
  await hand(page, 'Put back').click();
  await expect(print(page, 5)).toHaveAccessibleName('Page 5');
  await expect(main(page)).toHaveAttribute('aria-disabled', 'true');
  await busyTable(page);
  await page.getByRole('button', { name: 'As it was' }).click();
  expect(await order(page)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
  await expect(main(page)).toHaveText('Save the new PDF, 12 pages');
});

test('several are chosen with Ctrl and Shift, as in a folder', async ({ page }) => {
  await open(page);
  await print(page, 2).click();
  await print(page, 4).click({ modifiers: ['Shift'] });
  expect(await chosen(page)).toEqual([2, 3, 4]);
  // Held down for both. Edge enlarges a picture when Ctrl is pressed twice, and hears nothing else.
  await page.keyboard.down('Control');
  await print(page, 3).click();
  await print(page, 6).click();
  await page.keyboard.up('Control');
  expect(await chosen(page)).toEqual([2, 4, 6]);
  await hand(page, 'Leave out').click();
  await expect(main(page)).toHaveText('Save the new PDF, 9 pages');
  await print(page, 1).click();
  await print(page, 1).click();
  expect(await chosen(page)).toEqual([]);
  await expect(hand(page, 'Turn')).toHaveAttribute('aria-disabled', 'true');
});

// ---- with the mouse ----

/** Pulls to the left half of another page, or to the right one. */
async function pull(page: Page, from: number, to: number, half: 'left' | 'right'): Promise<void> {
  const [a, b] = await Promise.all([
    print(page, from).boundingBox(),
    print(page, to).boundingBox(),
  ]);
  if (!a || !b) throw new Error('a page is not there');
  await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2);
  await page.mouse.down();
  await page.mouse.move(a.x + a.width / 2 + 9, a.y + a.height / 2 + 3);
  await page.mouse.move(b.x + b.width * (half === 'left' ? 0.2 : 0.8), b.y + b.height / 2, {
    steps: 4,
  });
}

test('a page can be pulled to another place', async ({ page }) => {
  await page.setViewportSize(SIZES.large);
  await open(page);
  await pull(page, 5, 2, 'left');
  await expect(page.locator('.pulled')).toHaveCount(1);
  await look(page, 'pages-pulled');
  await page.mouse.up();
  await expect(page.locator('.pulled, [data-drop]')).toHaveCount(0);
  expect((await order(page)).slice(0, 6)).toEqual([1, 5, 2, 3, 4, 6]);
  expect(await chosen(page)).toEqual([5]);
  // Towards the end too.
  await pull(page, 5, 8, 'right');
  await page.mouse.up();
  expect((await order(page)).slice(0, 9)).toEqual([1, 2, 3, 4, 6, 7, 8, 5, 9]);
  await pull(page, 5, 2, 'left');
  await page.mouse.up();
  // The chosen ones go together.
  await print(page, 1).click({ modifiers: ['Control'] });
  await pull(page, 1, 4, 'right');
  await page.mouse.up();
  expect((await order(page)).slice(0, 6)).toEqual([2, 3, 4, 1, 5, 6]);
});

test('Esc lets a page go back, and a small tremble is a click', async ({ page }) => {
  await page.setViewportSize(SIZES.large);
  await open(page);
  await pull(page, 5, 2, 'left');
  await page.keyboard.press('Escape');
  await page.mouse.up();
  expect((await order(page)).slice(0, 5)).toEqual([1, 2, 3, 4, 5]);
  const box = await print(page, 3).boundingBox();
  await page.mouse.move((box?.x ?? 0) + 20, (box?.y ?? 0) + 20);
  await page.mouse.down();
  await page.mouse.move((box?.x ?? 0) + 22, (box?.y ?? 0) + 21);
  await page.mouse.up();
  expect(await chosen(page)).toEqual([3]);
});

test('the list rolls on while a page is held at its edge', async ({ page }) => {
  await page.setViewportSize(SIZES.small);
  await open(page, 'appendix.pdf');
  const scroll = page.locator('.panel .scroll');
  await print(page, 1).scrollIntoViewIfNeeded();
  const first = await print(page, 1).boundingBox();
  const box = await scroll.boundingBox();
  if (!first || !box) throw new Error('nothing there');
  await page.mouse.move(first.x + 20, first.y + 20);
  await page.mouse.down();
  await page.mouse.move(first.x + 40, box.y + box.height - 10, { steps: 3 });
  // The mouse rests, and the list goes on to its end.
  await expect(print(page, 28)).toBeInViewport({ ratio: 1 });
  // There it stops, though the pulled page makes the list longer.
  const top = () => scroll.evaluate((it) => it.scrollTop);
  const end = await top();
  await page.waitForTimeout(300);
  expect((await top()) - end).toBeLessThan(40);
  const resting = await top();
  await page.waitForTimeout(200);
  expect(await top()).toBe(resting);
  await page.mouse.up();
  expect((await order(page)).indexOf(1)).toBeGreaterThan(20);
});

test('PDFs are put in order with the mouse too', async ({ page }) => {
  await page.goto('/?by-hand');
  await expect(title(page)).toHaveText('Bring something in');
  await page.evaluate(() => window.standIn.dropPapers('a.pdf', 'b.pdf', 'c.pdf'));
  const names = page.locator('.rows strong .for-ears');
  const middle = async (name: string) => {
    const box = await page.getByRole('listitem').filter({ hasText: name }).boundingBox();
    if (!box) throw new Error(name);
    return { x: box.x + 90, y: box.y + box.height / 2 };
  };
  const [from, to] = [await middle('c.pdf'), await middle('a.pdf')];
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y - 12, { steps: 4 });
  await page.mouse.up();
  await expect(names).toHaveText(['c.pdf', 'a.pdf', 'b.pdf']);
  const [first, second] = [await middle('c.pdf'), await middle('a.pdf')];
  await page.mouse.move(first.x, first.y);
  await page.mouse.down();
  await page.mouse.move(second.x + 30, second.y + 12, { steps: 4 });
  await page.mouse.up();
  await expect(names).toHaveText(['a.pdf', 'c.pdf', 'b.pdf']);
});

// ---- by keyboard, and for ears ----

test('everything works by keyboard', async ({ page }) => {
  await open(page);
  await print(page, 1).focus();
  await page.keyboard.press('ArrowDown');
  await expect(print(page, 4)).toBeFocused();
  await page.keyboard.press('Shift+ArrowRight');
  expect(await chosen(page)).toEqual([4, 5]);
  await page.keyboard.press('Alt+ArrowLeft');
  expect((await order(page)).slice(0, 6)).toEqual([1, 2, 4, 5, 3, 6]);
  // The focus stays on the page that it was on.
  await expect(print(page, 5)).toBeFocused();
  await page.keyboard.press('Alt+ArrowDown');
  expect((await order(page)).slice(0, 8)).toEqual([1, 2, 3, 6, 7, 4, 5, 8]);
  await page.keyboard.press('Delete');
  await expect(main(page)).toHaveText('Save the new PDF, 10 pages');
  await page.keyboard.press('Control+a');
  expect(await chosen(page)).toHaveLength(12);
  await page.keyboard.press('Escape');
  expect(await chosen(page)).toEqual([]);
  await page.keyboard.press('End');
  await expect(print(page, 12)).toBeFocused();
  await page.keyboard.press('ArrowRight');
  await expect(print(page, 12)).toBeFocused();
  await page.keyboard.press('Control+Home');
  await expect(print(page, 1)).toBeFocused();
  // Ctrl only walks, and the space bar chooses.
  expect(await chosen(page)).toEqual([12]);
  await page.keyboard.press('Space');
  expect((await chosen(page)).toSorted((a, b) => a - b)).toEqual([1, 12]);
  await page.keyboard.press('Enter');
  await expect(title(page)).toHaveText('Making the new PDF');
});

test('what happened is read aloud', async ({ page }) => {
  await open(page);
  const heard = page.locator('.panel [role=status]');
  await print(page, 3).click();
  await hand(page, 'Turn').click();
  await expect(heard).toHaveText('Page 3, turned to the right');
  await hand(page, 'Move earlier').click();
  await expect(heard).toHaveText('Page 3, now number 2 of 12');
  await hand(page, 'Leave out').click();
  await expect(heard).toHaveText('Page 3, left out');
  await page.getByRole('button', { name: 'As it was' }).click();
  await expect(heard).toHaveText('All pages are as they were');
});

test('only the pages that can be seen are drawn', async ({ page }) => {
  await open(page, 'book.pdf');
  await expect(page.getByRole('option')).toHaveCount(900);
  const drawn = () =>
    page.evaluate(() =>
      window.standIn.calls.filter(([name]) => name === 'drawPages').map((c) => c[1]),
    );
  expect((await drawn()).length).toBeLessThan(4);
  await page.locator('.panel .scroll').evaluate((it) => it.scrollTo(0, it.scrollHeight));
  await expect(print(page, 900).locator('img')).toBeVisible();
  expect((await drawn()).length).toBeLessThan(8);
  // Back from another room they are there at once.
  const before = (await drawn()).length;
  await page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
  await page.getByRole('navigation').getByRole('button', { name: 'Documents' }).click();
  await expect(print(page, 1).locator('img')).toBeVisible();
  expect((await drawn()).length).toBe(before);
});

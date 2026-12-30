import type { Page } from '@playwright/test';
import { expect, look, open, test } from './look';

const calls = (page: Page) => page.evaluate(() => window.standIn.calls.map(([name]) => name));

async function askedDuringWork(page: Page, query = '', files = ['a.heic', 'b.mkv']): Promise<void> {
  await open(page, query);
  await page.evaluate((names) => window.standIn.drop(...names), files);
  await page.getByRole('button', { name: /^Convert (it|all)/ }).click();
  await page.evaluate(() => window.standIn.close());
  await expect(page.getByRole('dialog')).toBeVisible();
}

for (const season of ['winter', 'summer']) {
  test(`closing during a job looks as it did in ${season}`, async ({ page }) => {
    await askedDuringWork(page, `season=${season}`);
    await look(page, `closing-${season}`);
  });
}

test('the safe answer is the first one, and Esc means the same', async ({ page }) => {
  await askedDuringWork(page);
  const question = page.getByRole('dialog', { name: '2 files are still converting. Stop them?' });
  await expect(question.getByRole('button', { name: 'Keep converting' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(question).toBeHidden();
  expect(await calls(page)).toEqual(['convert', 'stayOpen']);

  await page.evaluate(() => window.standIn.close());
  await expect(question.getByRole('button', { name: 'Keep converting' })).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect.poll(() => calls(page)).toEqual(['convert', 'stayOpen', 'close']);
});

// A page may refuse Esc only once until the next click. After that the browser closes the box itself.
test('Esc is an answer every time, not only the first time', async ({ page }) => {
  await askedDuringWork(page);
  const question = page.getByRole('dialog');
  for (const times of [1, 2, 3]) {
    await page.keyboard.press('Escape');
    await expect(question).toBeHidden();
    await expect.poll(() => calls(page)).toEqual(['convert', ...Array(times).fill('stayOpen')]);
    await page.evaluate(() => window.standIn.close());
    await expect(question).toBeVisible();
  }
});

test('when the work ends, there is nothing left to ask', async ({ page }) => {
  await askedDuringWork(page, '', ['a.heic']);
  await expect(page.getByRole('dialog')).toHaveAccessibleName(
    '1 file is still converting. Stop it?',
  );
  await page.evaluate(() =>
    window.standIn.say('a.heic', { is: 'done', path: 'C:\\a.jpg', proof: 'Checked.', notes: [] }),
  );
  await expect(page.getByRole('dialog')).toBeHidden();
  await expect(page.locator('.panel h2')).toHaveText('Your file is ready');
  expect(await calls(page)).toContain('stayOpen');
});

test('without work the window may close at once', async ({ page }) => {
  await open(page);
  await page.evaluate(() => window.standIn.close());
  await expect.poll(() => calls(page)).toEqual(['close']);
  await expect(page.getByRole('dialog')).toBeHidden();
});

test('work in the office is asked about too', async ({ page }) => {
  await askedDuringWork(page, '', ['a.heic']);
  await page.getByRole('button', { name: 'Keep converting' }).click();
  await page.evaluate(() => window.standIn.dropPapers('a.pdf', 'b.pdf'));
  await page.getByRole('navigation').getByRole('button', { name: 'Documents' }).click();
  await page.evaluate(() => window.standIn.dropPapers('a.pdf', 'b.pdf'));
  await page.getByRole('button', { name: /^Join/ }).click();
  await page.evaluate(() => window.standIn.close());
  await expect(page.getByRole('dialog')).toHaveAccessibleName(
    '2 jobs are still running. Stop them?',
  );
  await expect(page.getByRole('button', { name: 'Keep working' })).toBeFocused();
});

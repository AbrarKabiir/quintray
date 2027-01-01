import type { Page } from '@playwright/test';
import { expect, look, open, test } from './look';

const button = (page: Page, name: string) =>
  page.locator('.panel').getByRole('button', { name, exact: true });
const title = (page: Page) => page.getByRole('heading', { level: 2 });
const row = (page: Page, name: string) => page.locator('.deadlines > li').filter({ hasText: name });

async function deadlines(page: Page, query = ''): Promise<void> {
  await open(page, query);
  await page.getByRole('navigation').getByRole('button', { name: 'Study' }).click();
  await page.getByRole('radio', { name: 'Deadlines' }).click();
}

for (const season of ['winter', 'summer']) {
  test(`deadlines in ${season} look as they did`, async ({ page }) => {
    await deadlines(page, `season=${season}`);
    await look(page, `deadlines-list-${season}`);
  });

  test(`no deadlines in ${season} look as they did`, async ({ page }) => {
    await deadlines(page, `season=${season}&dates=none`);
    await look(page, `deadlines-none-${season}`);
  });
}

test('what is due next is first, and what was missed is red', async ({ page }) => {
  await deadlines(page);
  await expect(title(page)).toHaveText('3 deadlines to come');
  await expect(row(page, 'Reading for week 14')).toContainText('It was yesterday at 11:59 pm');
  await expect(row(page, 'Reading for week 14')).toHaveClass(/over/);
  await expect(row(page, 'Quiz 5')).toContainText('Today at 11:59 pm');
  await expect(row(page, 'Networks lab 3')).toContainText('On Thursday at 11:59 pm');
  await expect(row(page, 'Final exam')).toContainText('On 12 January');
});

test('one that is done leaves the list and the greeting', async ({ page }) => {
  await deadlines(page);
  await expect(page.locator('.greeting')).toContainText('1 deadline today');
  await button(page, 'Quiz 5 is done').click();
  await expect(title(page)).toHaveText('2 deadlines to come');
  await expect(page.locator('.greeting')).not.toContainText('deadline');
  await page.getByText('2 done').click();
  await button(page, 'Quiz 5 is not done').click();
  await expect(title(page)).toHaveText('3 deadlines to come');
});

test('one can be left out, and comes back', async ({ page }) => {
  await deadlines(page);
  const lab = row(page, 'Networks lab 3');
  await lab.getByText('More', { exact: true }).click();
  await expect(lab).toContainText('at most four pages');
  await button(page, 'Do not show this any more').click();
  await expect(lab).toHaveCount(0);
  await button(page, 'Show it again').click();
  await expect(lab).toHaveCount(1);
});

test('a calendar comes from the button, and from any room', async ({ page }) => {
  await deadlines(page, 'dates=none&file=D:\\portal.ics');
  await button(page, 'Choose a calendar file').click();
  await expect(page.locator('.left-out')).toHaveText('5 deadlines added.');
  await page.getByRole('navigation').getByRole('button', { name: 'Convert' }).click();
  await page.evaluate(() => window.standIn.drop('portal.ics'));
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Study');
  await expect(page.locator('.left-out')).toHaveText(
    'No new deadlines, 1 changed, 4 were there already.',
  );
});

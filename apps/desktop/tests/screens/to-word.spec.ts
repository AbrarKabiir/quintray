import type { Page } from '@playwright/test';
import type { JobState } from '../../src/core/core';
import { expect, look, SIZES, test } from './look';

const REPORT = 'lab-report.pdf';
const main = (page: Page) => page.locator('.panel .main');
const title = (page: Page) => page.getByRole('heading', { level: 2 });
const row = (page: Page, name: string) => page.getByRole('listitem').filter({ hasText: name });

type Done = Extract<JobState, { is: 'done' }>;
const word = (name: string, over: Partial<NonNullable<Done['report']>> = {}): JobState => ({
  is: 'done',
  path: `C:\\Users\\Sam\\Documents\\${name.replace('.pdf', '.docx')}`,
  proof: '12 pages in the PDF, 12 in Word. 3,921 of 4,002 words kept.',
  notes: ['Word had to guess what is a paragraph and what is a table. Read it once.'],
  report: {
    pages: [12, 12],
    words: [4002, 3921],
    pictures: [7, 7],
    tables: 3,
    lookAt: [
      { page: 6, missing: 81, words: ['throughput', '17', 'ms', 'turnaround', 'quantum'] },
      { page: 9, missing: 0, words: [] },
    ],
    ...over,
  },
});

async function open(page: Page, names: string[], query = ''): Promise<void> {
  await page.goto(`/?by-hand&microsoft=yes&${query}`);
  await expect(title(page)).toHaveText('Bring something in');
  await page.evaluate((n) => window.standIn.dropPapers(...n), names);
  await page.getByRole('radio', { name: 'To Word' }).click();
  await main(page).click();
}
const say = (page: Page, name: string, state: JobState) =>
  page.evaluate(([n, s]) => window.standIn.say(n, s), [name, state] as const);

async function report(page: Page, query = ''): Promise<void> {
  await open(page, [REPORT], query);
  await say(page, REPORT, word(REPORT));
  await expect(title(page)).toHaveText('Your Word file is ready');
}

for (const season of ['winter', 'summer']) {
  test(`the report in ${season} looks as it did`, async ({ page }) => {
    await report(page, `season=${season}`);
    await look(page, `to-word-report-${season}`);
  });

  test(`a page to check in ${season} looks as it did`, async ({ page }) => {
    await report(page, `season=${season}`);
    await main(page).click();
    await expect(page.locator('.proof-page img')).toBeVisible();
    await look(page, `to-word-check-${season}`);
  });
}

test('the report in the smallest window looks as it did', async ({ page }) => {
  await page.setViewportSize(SIZES.small);
  await report(page);
  await look(page, 'to-word-small');
});

test('it says what was kept, and calls nothing perfect', async ({ page }) => {
  await report(page);
  const kept = page.getByRole('list', { name: 'What was kept' });
  await expect(kept.getByRole('listitem')).toHaveText([
    'Pages12 of 12',
    'Words98%',
    'Pictures7 of 7',
    'Tables3 in Word',
  ]);
  await expect(page.locator('.panel')).toContainText('read it once');
  await expect(page.locator('.panel')).not.toContainText(/perfect|identical|exact/i);
});

test('the pages to check come one after the other', async ({ page }) => {
  await report(page);
  await expect(main(page)).toHaveText('Check pages 6 and 9');
  await main(page).click();
  await expect(title(page)).toHaveText('Page 6 of your PDF');
  await expect(main(page)).toBeFocused();
  await expect(page.locator('.panel')).toContainText('81 words are missing or changed in Word.');
  await expect(page.locator('.missing mark')).toHaveCount(5);
  await expect(page.getByRole('img', { name: 'Page 6 of lab-report.pdf' })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(title(page)).toHaveText('Page 9 of your PDF');
  await expect(page.locator('.panel')).toContainText('It looks different in Word.');
  await main(page).click();
  // They have been looked at, so the next thing comes first now.
  await expect(main(page)).toHaveText('Do something else');
  await page.getByRole('button', { name: 'Check pages 6 and 9' }).click();
  await page.keyboard.press('Escape');
  await expect(title(page)).toHaveText('Your Word file is ready');
});

test('nothing is asked for when every page is alike', async ({ page }) => {
  await open(page, [REPORT]);
  await say(page, REPORT, word(REPORT, { words: [4002, 4002], lookAt: [], tables: 0 }));
  await expect(main(page)).toHaveText('Do something else');
  await expect(page.getByRole('button', { name: /^Check/ })).toHaveCount(0);
  await expect(page.locator('.report')).toContainText('Words100%');
});

test('each of several files has its own pages to check', async ({ page }) => {
  await open(page, [REPORT, 'essay.pdf']);
  await say(page, REPORT, word(REPORT));
  await say(
    page,
    'essay.pdf',
    word('essay.pdf', { lookAt: [{ page: 2, missing: 1, words: ['a'] }] }),
  );
  await expect(title(page)).toHaveText('Both files are ready');
  await expect(row(page, 'lab-report')).toContainText('3,921 of 4,002 words kept');
  await look(page, 'to-word-several');
  await row(page, 'essay').getByRole('button', { name: 'Check page 2' }).click();
  await expect(title(page)).toHaveText('Page 2 of your PDF');
  await expect(page.getByRole('img', { name: 'Page 2 of essay.pdf' })).toBeVisible();
  await main(page).click();
  await expect(title(page)).toHaveText('Both files are ready');
});

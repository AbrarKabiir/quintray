import type { Page } from '@playwright/test';
import { expect, look, open, SIZES, test } from './look';

const button = (page: Page, name: string | RegExp) =>
  page.locator('.panel').getByRole('button', { name, exact: typeof name === 'string' });
const title = (page: Page) => page.getByRole('heading', { level: 2 });
const calls = (page: Page, of: string) =>
  page.evaluate((of) => window.standIn.calls.filter(([name]) => name === of), of);
const heard = (page: Page) => page.locator('.panel [role=status]').first();

async function study(page: Page, query = ''): Promise<void> {
  await open(page, query);
  await page.getByRole('navigation').getByRole('button', { name: 'Study' }).click();
  await expect(page.getByRole('radio', { name: 'Today' })).toBeChecked();
}

for (const season of ['winter', 'summer']) {
  test(`a question in ${season} looks as it did`, async ({ page }) => {
    await study(page, `season=${season}`);
    await look(page, `study-question-${season}`);
  });

  test(`an answer with its working in ${season} looks as it did`, async ({ page }) => {
    await study(page, `season=${season}`);
    await page.getByLabel('Your answer').fill('192.168.10.0');
    await button(page, 'Check it').click();
    await look(page, `study-answer-${season}`);
  });

  test(`the end of the day in ${season} looks as it did`, async ({ page }) => {
    await study(page, `season=${season}&study=done`);
    await look(page, `study-done-${season}`);
  });

  test(`the attic without cards in ${season} looks as it did`, async ({ page }) => {
    await study(page, `season=${season}&study=none&dates=none`);
    await look(page, `study-none-${season}`);
  });
}

for (const size of ['small', 'large'] as const) {
  test(`an answer in the ${size} window looks as it did`, async ({ page }) => {
    await page.setViewportSize(SIZES[size]);
    await study(page);
    await page.getByLabel('Your answer').fill('192.168.10.64');
    await button(page, 'Check it').click();
    await look(page, `study-answer-${size}`);
  });
}

test('a whole day goes by with the keyboard alone', async ({ page }) => {
  await study(page);
  await expect(title(page)).toHaveText('3 cards left today');
  const field = page.getByLabel('Your answer');
  await field.fill('192.168.10.64');
  await field.press('Enter');
  await expect(page.locator('.verdict')).toHaveText('Right, 192.168.10.64');
  // The likely answer has the focus, and says when the card comes back.
  await expect(button(page, 'Good 8 days')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(title(page)).toHaveText('2 cards left today');

  // This one is only turned over. A number is an answer too.
  await expect(button(page, 'Show the answer')).toBeFocused();
  await page.keyboard.press('2');
  expect(await calls(page, 'answerCard')).toHaveLength(1);
  await page.keyboard.press('Enter');
  await expect(page.locator('.answer')).toContainText('circular wait');
  await page.keyboard.press('4');
  await expect(title(page)).toHaveText('1 card left today');

  await expect(field).toBeFocused();
  await page.keyboard.type('11101110');
  await page.keyboard.press('Enter');
  await expect(page.locator('.verdict')).toHaveText('Right, 11101110');
  await expect(button(page, /^Good/)).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(title(page)).toHaveText('Done for today');
  await expect(heard(page)).toHaveText('Done for today');
  expect(await calls(page, 'answerCard')).toEqual([
    ['answerCard', 1, 3],
    ['answerCard', 2, 4],
    ['answerCard', 3, 3],
  ]);
});

test('a wrong answer suggests to ask again, and the card stays for today', async ({ page }) => {
  await study(page);
  await page.getByLabel('Your answer').fill('192.168.10.0');
  await button(page, 'Check it').click();
  await expect(page.locator('.verdict')).toHaveText('Not 192.168.10.0');
  await expect(heard(page)).toHaveText('Not right. 192.168.10.64 /26');
  await expect(page.locator('.panel .main')).toHaveText('Againtoday');
  await button(page, 'Again today').click();
  await expect(title(page)).toHaveText('3 cards left today');
  await expect(page.locator('.question')).toContainText('four conditions');
});

test('whoever knows nothing sees the answer', async ({ page }) => {
  await study(page);
  await button(page, 'Show the answer').click();
  await expect(page.locator('.verdict')).toHaveCount(0);
  await expect(page.locator('.answer')).toHaveText('192.168.10.64 /26');
  await expect(page.locator('.panel .main')).toHaveText('Againtoday');
});

test('a double click shows the answer and grades nothing', async ({ page }) => {
  await study(page);
  await button(page, 'Show the answer').dblclick();
  await expect(page.locator('.answer')).toBeVisible();
  expect(await calls(page, 'answerCard')).toEqual([]);
});

test('the last answer can be taken back', async ({ page }) => {
  await study(page);
  await expect(button(page, 'Take the last answer back')).toHaveCount(0);
  await button(page, 'Show the answer').click();
  await button(page, 'Easy 16 days').click();
  await button(page, 'Take the last answer back').click();
  await expect(title(page)).toHaveText('3 cards left today');
  await expect(page.locator('.question')).toContainText('192.168.10.77');
  // It is asked again, and does not show its answer.
  await expect(page.locator('.answer')).toHaveCount(0);
});

test('the day can be looked at once more, and nothing is written down', async ({ page }) => {
  await study(page, 'study=done');
  await expect(page.locator('.intro')).toHaveText(
    '3 cards answered. The next ones come back on Thursday. 4 new ones wait for another day.',
  );
  await expect(page.locator('.quote')).toHaveText('Quiz 5 is due today at 11:59 pm.');
  await button(page, 'Go through them once more').click();
  await expect(title(page)).toHaveText('Once more, 1 of 3');
  await button(page, 'Show the answer').click();
  await button(page, 'Next card').click();
  await expect(title(page)).toHaveText('Once more, 2 of 3');
  await page.keyboard.press('Escape');
  await expect(title(page)).toHaveText('Done for today');
  expect(await calls(page, 'answerCard')).toEqual([]);
});

test('many cards have one line, and a card keeps its place in it', async ({ page }) => {
  await study(page, 'study=many');
  await expect(title(page)).toHaveText('90 cards left today');
  await expect(page.locator('.day i')).toHaveCount(2);
});

test('the way back to the page of a card', async ({ page }) => {
  await study(page);
  await button(page, 'Show the answer').click();
  await button(page, 'Good 8 days').click();
  await button(page, 'Show the answer').click();
  await button(page, 'lecture-04.pdf, page 18').click();
  await expect(title(page)).toHaveText('lecture-04.pdf');
  await expect(page.locator('.found-sheet i')).toHaveCount(2);
  // It came from a card, so it does not offer to make one.
  await expect(button(page, 'Make a card from this')).toHaveCount(0);
  await button(page, 'Back').click();
  // The answer is still there, and waits to be graded.
  await expect(page.locator('.answer')).toContainText('circular wait');
});

for (const [is, words] of [
  ['gone', /^lecture-04.pdf is not in the folders/],
  ['outside', /^Find does not search the folder/],
] as const) {
  test(`a page that is ${is} says so on its card`, async ({ page }) => {
    await study(page, `page=${is}`);
    await button(page, 'Show the answer').click();
    await button(page, 'Good 8 days').click();
    await button(page, 'Show the answer').click();
    await button(page, 'lecture-04.pdf, page 18').click();
    await expect(page.locator('.left-out')).toHaveText(words);
    await expect(page.locator('.answer')).toBeVisible();
  });
}

test('trouble is told in words, and the card stays', async ({ page }) => {
  await study(page, 'broken');
  await button(page, 'Show the answer').click();
  await button(page, 'Good 8 days').click();
  await expect(page.getByRole('alert')).toHaveText(
    'Your cards could not be saved, because the drive is full.',
  );
  await expect(title(page)).toHaveText('3 cards left today');
  await expect(page.locator('.answer')).toBeVisible();
});

test('cards of a newer Quintray are not touched', async ({ page }) => {
  await study(page, 'study=newer');
  await expect(page.getByRole('alert')).toHaveText(/saved by a newer Quintray/);
  await expect(button(page, 'Try again')).toBeVisible();
  // It stays true on every page.
  await page.getByRole('radio', { name: 'Deadlines' }).click();
  await expect(page.getByRole('alert')).toHaveText(/saved by a newer Quintray/);
});

test('a damaged file and a wrong clock are named', async ({ page }) => {
  await study(page, 'study=broken');
  await expect(page.locator('.problem')).toHaveText(/The damaged one is kept/);
  await study(page, 'study=late');
  await expect(page.locator('.problem')).toHaveText(/Is the clock of this PC right/);
});

test('the greeting says what the day has', async ({ page }) => {
  await open(page);
  const greeting = page.locator('.greeting');
  await expect(greeting).toHaveText('Good evening. 3 cards and 1 deadline today.');
  await study(page, 'study=done&dates=none');
  await expect(greeting).toHaveText('Good evening');
});

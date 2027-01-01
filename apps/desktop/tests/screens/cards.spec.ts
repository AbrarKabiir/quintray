import type { Page } from '@playwright/test';
import { expect, look, open, test } from './look';

const button = (page: Page, name: string | RegExp) =>
  page.locator('.panel').getByRole('button', { name, exact: typeof name === 'string' });
const title = (page: Page) => page.getByRole('heading', { level: 2 });
const rows = (page: Page) => page.locator('.cards > li');
const calls = (page: Page, of: string) =>
  page.evaluate((of) => window.standIn.calls.filter(([name]) => name === of), of);

async function cards(page: Page, query = ''): Promise<void> {
  await open(page, query);
  await page.getByRole('navigation').getByRole('button', { name: 'Study' }).click();
  await page.getByRole('radio', { name: 'Cards' }).click();
}

for (const season of ['winter', 'summer']) {
  test(`all cards in ${season} look as they did`, async ({ page }) => {
    await cards(page, `season=${season}`);
    await expect(rows(page)).toHaveCount(5);
    await look(page, `cards-all-${season}`);
  });

  test(`a card on paper in ${season} looks as it did`, async ({ page }) => {
    await cards(page, `season=${season}`);
    await button(page, /^Change Which subnet/).click();
    await look(page, `cards-form-${season}`);
  });
}

test('a card is written and kept', async ({ page }) => {
  await cards(page);
  await button(page, 'Make a card').click();
  await expect(page.getByLabel('Question')).toBeFocused();
  await page.keyboard.type('Which port has SSH?');
  // It says what is missing, and the button does nothing before.
  await expect(page.locator('#waits')).toHaveText('It needs an answer.');
  await button(page, 'Keep this card').click({ force: true });
  expect(await calls(page, 'addCard')).toEqual([]);
  await page.getByRole('textbox', { name: 'Answer', exact: true }).fill('22');
  await page.getByLabel('Tags').fill('networks,  exam ,');
  await page.getByRole('switch', { name: 'Type the answer' }).click();
  await button(page, 'Keep this card').click();
  await expect(title(page)).toHaveText('6 cards');
  await expect(rows(page).first()).toContainText('Which port has SSH?');
  expect(await calls(page, 'addCard')).toEqual([
    [
      'addCard',
      {
        ...{ front: 'Which port has SSH?', back: '22', working: '' },
        ...{ tags: ['networks', 'exam'], typed: 'number' },
      },
      null,
    ],
  ]);
});

test('Ctrl Enter keeps a card and begins the next one with the same tags', async ({ page }) => {
  await cards(page);
  await button(page, 'Make a card').click();
  await page.getByLabel('Question').fill('one');
  await page.getByRole('textbox', { name: 'Answer', exact: true }).fill('1');
  await page.getByLabel('Tags').fill('os');
  await page.getByLabel('Tags').press('Control+Enter');
  await expect(page.getByLabel('Question')).toHaveValue('');
  await expect(page.getByLabel('Question')).toBeFocused();
  await expect(page.getByLabel('Tags')).toHaveValue('os');
  expect(await calls(page, 'addCard')).toHaveLength(1);
});

test('a card is changed, deleted and brought back', async ({ page }) => {
  await cards(page);
  await button(page, 'Change Which port has HTTPS?').click();
  await expect(page.getByRole('switch', { name: 'Type the answer' })).toBeChecked();
  await page.getByLabel('Question').fill('Which port does HTTPS use?');
  await button(page, 'Keep this card').click();
  await expect(rows(page).filter({ hasText: 'does HTTPS use' })).toHaveCount(1);

  await button(page, 'Change Which port does HTTPS use?').click();
  await button(page, 'Delete this card').click();
  await expect(rows(page)).toHaveCount(4);
  await button(page, 'Bring it back').click();
  await expect(rows(page)).toHaveCount(5);
  await expect(button(page, 'Bring it back')).toHaveCount(0);
});

test('cards are found by their words and tags', async ({ page }) => {
  await cards(page);
  await page.getByLabel('Search your cards').fill('os');
  await expect(rows(page)).toHaveCount(2);
  await page.getByLabel('Search your cards').fill('os paging');
  await expect(page.locator('.left-out')).toHaveText(/No card has these words/);
});

test('a page that was found becomes a card with its sentence', async ({ page }) => {
  await open(page);
  await page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
  await page.getByLabel('Search your files').fill('banker');
  await page.locator('.says').first().click();
  await button(page, 'Make a card from this').click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Study');
  await expect(page.locator('.intro')).toHaveText(
    'From os-week-5.pptx, slide 9. The card keeps the way back.',
  );
  await expect(page.getByRole('textbox', { name: 'Answer', exact: true })).toHaveValue(
    'The banker’s algorithm avoids deadlock by checking for a safe state.',
  );
  await page.keyboard.type('What does the banker’s algorithm do?');
  await button(page, 'Keep this card').click();
  const [[, , place] = []] = await calls(page, 'addCard');
  expect(place).toEqual({
    path: 'C:\\Users\\Sam\\Documents\\OS\\os-week-5.pptx',
    spot: '"slide 9"',
    asked: 'banker',
  });
});

test('cards come from a file and go into one', async ({ page }) => {
  await cards(page);
  await button(page, 'Bring cards in').click();
  await expect(page.locator('.left-out')).toHaveText(
    '1 card added, 2 lines have no question or no answer.',
  );
  await expect(title(page)).toHaveText('6 cards');
  await button(page, 'Save all for Anki').click();
  await expect(page.locator('.left-out')).toHaveText('Saved. In Anki, choose “Import File”.');
  expect(await calls(page, 'show')).toEqual([['show', 'D:\\Cards\\Quintray cards.txt']]);
});

test('a text file that is dropped in the attic is read as cards', async ({ page }) => {
  await cards(page, 'study=none');
  await page.evaluate(() => window.standIn.drop('deck.txt'));
  await expect(title(page)).toHaveText('1 card');
  // A file without cards says so.
  await page.evaluate(() => window.standIn.drop('empty.txt'));
  await expect(page.getByRole('alert')).toHaveText(/There are no cards in this file/);
  // It is about this page. On another one nobody would know what it means.
  await page.getByRole('radio', { name: 'Practise' }).click();
  await expect(page.getByRole('alert')).toHaveCount(0);
  // A photo belongs somewhere else, as everywhere.
  await page.evaluate(() => window.standIn.drop('a.heic'));
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Convert');
});

test('so many new cards a day, and nonsense changes nothing', async ({ page }) => {
  await cards(page);
  const field = page.getByLabel(/New cards a day/);
  await field.fill('8');
  await field.press('Enter');
  expect(await calls(page, 'setAim')).toEqual([['setAim', { known: 90, newADay: 8 }]]);
  await field.fill('a lot');
  await field.blur();
  await expect(field).toHaveValue('8');
  expect(await calls(page, 'setAim')).toHaveLength(1);
});

test('what could not be saved stays on the paper', async ({ page }) => {
  await cards(page, 'broken');
  await button(page, 'Make a card').click();
  await page.getByLabel('Question').fill('one');
  await page.getByRole('textbox', { name: 'Answer', exact: true }).fill('1');
  await button(page, 'Keep this card').click();
  await expect(page.getByRole('alert')).toHaveText(/drive is full/);
  await expect(page.getByLabel('Question')).toHaveValue('one');
});

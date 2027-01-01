import { expect, look, open, SIZES, test } from './look';

const link = 'History';

for (const season of ['winter', 'summer']) {
  for (const [state, query] of [
    ['full', ''],
    ['empty', '&history=empty'],
  ] as const) {
    test(`${state} in ${season} looks as it did`, async ({ page }) => {
      await open(page, `season=${season}${query}`);
      await page.getByRole('button', { name: link }).click();
      await expect(page.getByRole('heading', { level: 2 })).toHaveText(
        state === 'full' ? 'Past jobs' : 'Nothing yet',
      );
      await look(page, `history-${state}-${season}`);
    });
  }
}

test('it scrolls in the smallest window', async ({ page }) => {
  await page.setViewportSize(SIZES.small);
  await open(page);
  await page.getByRole('button', { name: link }).click();
  await expect(page.getByRole('heading', { name: 'Today' })).toBeVisible();
  await expect(page.locator('.panel .main')).toBeInViewport({ ratio: 1 });
  await look(page, 'history-small');
});

test('each job says what became of it, and leads to its folder', async ({ page }) => {
  await open(page);
  await page.getByRole('button', { name: link }).click();
  await expect(page.getByRole('heading', { level: 3 })).toHaveText([
    'Today',
    'Yesterday',
    '12 December',
  ]);
  const row = (name: string) => page.getByRole('listitem').filter({ hasText: name });
  await expect(row('IMG_2040.jpg')).toContainText('Converted to JPG');
  await expect(row('old-camera.avi')).toContainText('Not saved. ');
  await expect(row('old-camera.avi').getByRole('button')).toHaveCount(0);
  // Nothing is offered that would lead nowhere.
  await expect(row('talk.mp3')).toContainText('moved or deleted since');
  await expect(row('talk.mp3').getByRole('button')).toHaveCount(0);
  await row('IMG_2040.jpg').getByRole('button', { name: 'Show IMG_2040.jpg' }).click();
  expect(await page.evaluate(() => window.standIn.calls)).toEqual([
    ['show', 'C:\\Users\\Sam\\Pictures\\IMG_2040.jpg'],
  ]);
});

test('the list can be forgotten, after a second word', async ({ page }) => {
  await open(page);
  await page.getByRole('button', { name: link }).click();
  await page.getByRole('button', { name: 'Forget this list' }).click();
  await expect(page.getByText('Only the list goes. Your files stay.')).toBeVisible();
  await page.getByRole('button', { name: 'Keep it' }).click();
  await expect(page.getByRole('button', { name: 'Forget this list' })).toBeFocused();
  await page.keyboard.press('Enter');
  await page.getByRole('button', { name: 'Forget it' }).click();
  await expect(page.getByRole('heading', { level: 2 })).toHaveText('Nothing yet');
  expect(await page.evaluate(() => window.standIn.calls)).toEqual([['forgetHistory']]);
});

test('a job that ends while the list is open appears in it', async ({ page }) => {
  await open(page, 'history=empty');
  await page.evaluate(() => window.standIn.drop('a.heic'));
  await page.getByRole('button', { name: 'Convert it' }).click();
  await page.getByRole('button', { name: link }).click();
  await expect(page.getByRole('heading', { level: 2 })).toHaveText('Nothing yet');
  await page.evaluate(() =>
    window.standIn.say('a.heic', {
      is: 'done',
      path: 'C:\\Users\\Sam\\Pictures\\a.jpg',
      proof: 'Checked.',
      notes: [],
    }),
  );
  await expect(page.getByRole('listitem')).toHaveText([/a\.jpg/]);
});

test('Esc, the main button and the menu lead back', async ({ page }) => {
  await open(page);
  const title = page.getByRole('heading', { level: 2 });
  const history = page.getByRole('button', { name: link });
  await history.click();
  await expect(history).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('Escape');
  await expect(title).toHaveText('Bring something in');
  await history.click();
  await page.getByRole('button', { name: 'Back to Convert' }).click();
  await expect(title).toHaveText('Bring something in');
  await history.click();
  await page
    .getByRole('navigation', { name: 'Tools' })
    .getByRole('button', { name: 'Find' })
    .click();
  await expect(title).toHaveText('Search everything you saved');
  await history.click();
  await page.getByRole('button', { name: 'Back to Find' }).click();
  await expect(title).toHaveText('Search everything you saved');
});

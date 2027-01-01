import type { Page } from '@playwright/test';
import { expect, look, open, test } from './look';

const button = (page: Page, name: string) =>
  page.locator('.panel').getByRole('button', { name, exact: true });
const title = (page: Page) => page.getByRole('heading', { level: 2 });
const field = (page: Page) => page.locator('.own-answer');

async function practise(page: Page, query = ''): Promise<void> {
  await open(page, query);
  await page.getByRole('navigation').getByRole('button', { name: 'Study' }).click();
  await page.getByRole('radio', { name: 'Practise' }).click();
  await expect(page.locator('.question')).toBeVisible();
}

for (const season of ['winter', 'summer']) {
  test(`a made-up question in ${season} looks as it did`, async ({ page }) => {
    await practise(page, `season=${season}`);
    await look(page, `practise-question-${season}`);
  });

  test(`a right answer in ${season} looks as it did`, async ({ page }) => {
    await practise(page, `season=${season}`);
    await page.getByRole('radio', { name: 'Subnets' }).click();
    await field(page).fill('192.168.10.64');
    await button(page, 'Check it').click();
    await look(page, `practise-right-${season}`);
  });

  test(`a wrong answer in ${season} looks as it did`, async ({ page }) => {
    await practise(page, `season=${season}`);
    await field(page).fill('10010010');
    await button(page, 'Check it').click();
    await look(page, `practise-wrong-${season}`);
  });
}

test('one question after the other, without the mouse', async ({ page }) => {
  await practise(page);
  await field(page).fill('1110 1110');
  await field(page).press('Enter');
  await expect(title(page)).toHaveText('1 of 1 right');
  await expect(page.locator('.verdict')).toHaveText('Right, 1110 1110');
  await expect(button(page, 'Next question')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(field(page)).toBeFocused();
  await expect(field(page)).toHaveValue('');
});

test('a mistake shows the steps and becomes a card once', async ({ page }) => {
  await practise(page);
  await button(page, 'Show me how').click();
  await expect(page.locator('.steps li')).toHaveCount(3);
  await expect(page.locator('.left-out')).toHaveText(/is a card now/);
  await expect(title(page)).toHaveText('0 of 1 right');
  for (let i = 0; i < 2; i += 1) {
    await button(page, 'Next question').click();
    await button(page, 'Show me how').click();
  }
  await expect(page.locator('.left-out')).toHaveText(/There is a card for this question/);
});

test('another topic asks something else at once', async ({ page }) => {
  await practise(page);
  await page.getByRole('radio', { name: 'Logic' }).click();
  await expect(page.locator('.question')).toContainText('last column');
  await expect(page.locator('.answer-line')).toContainText('from A B C = 000 to 111');
  await page.getByRole('radio', { name: 'Floats' }).click();
  await expect(page.locator('.question')).toContainText('32-bit float');
});

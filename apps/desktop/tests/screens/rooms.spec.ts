import { COMING } from '../../src/words';
import { expect, test } from './look';

// Their pictures, in both seasons, are part of shell.spec.ts.

const NAMES = { documents: 'Documents', share: 'Share', find: 'Find', study: 'Study' } as const;

for (const [tool, name] of Object.entries(NAMES)) {
  const { room, version, plans } = COMING[tool as keyof typeof COMING];
  test(`the ${room} is dark and says what is coming`, async ({ page }) => {
    await page.goto('/');
    await page.getByRole('navigation').getByRole('button', { name }).click();
    await expect(page.getByRole('heading', { level: 2 })).toHaveText(`The ${room} is still dark`);
    await expect(page.locator('.panel .intro')).toContainText(`version ${version}`);
    await expect(page.getByRole('listitem')).toHaveText([...plans]);
    // It never looks as if it could do something now.
    await expect(page.locator('.panel button')).toHaveText(['Go to Convert']);
  });
}

test('the way back works by keyboard, and the focus stays in the panel', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
  await page.getByRole('button', { name: 'Go to Convert' }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Convert');
  await expect(page.getByRole('button', { name: 'Choose files' })).toBeFocused();
});

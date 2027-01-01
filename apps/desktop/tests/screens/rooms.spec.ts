import { TOOL_NAMES } from '../../src/words';
import { expect, open, test } from './look';

test('every room is open, and says what can be done in it', async ({ page }) => {
  await open(page);
  for (const name of Object.values(TOOL_NAMES)) {
    await page.getByRole('navigation').getByRole('button', { name, exact: true }).click();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(name);
    await expect(page.getByRole('heading', { level: 2 })).not.toHaveText(/dark/);
    await expect(page.locator('.panel :is(button, input)').first()).toBeEnabled();
  }
});

test('the focus stays in the panel when a room changes what it shows', async ({ page }) => {
  await open(page);
  await page.getByRole('navigation').getByRole('button', { name: 'Study' }).click();
  await page.getByRole('radio', { name: 'Cards' }).focus();
  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('radio', { name: 'Practise' })).toBeFocused();
});

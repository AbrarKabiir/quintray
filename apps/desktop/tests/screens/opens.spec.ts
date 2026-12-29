import { expect, test } from '@playwright/test';

test('the page opens and asks nobody else for anything', async ({ page, baseURL }) => {
  const outside: string[] = [];
  const errors: string[] = [];
  page.on('request', (request) => {
    if (/^https?:/.test(request.url()) && !request.url().startsWith(String(baseURL))) {
      outside.push(request.url());
    }
  });
  page.on('pageerror', (error) => errors.push(error.message));

  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Quintray' })).toBeVisible();
  expect(outside).toEqual([]);
  expect(errors).toEqual([]);
});

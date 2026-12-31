import type { Page } from '@playwright/test';
import { expect, look, open, SIZES, test } from './look';

const title = (page: Page) => page.getByRole('heading', { level: 2 });
const place = (page: Page, nth: number) => page.getByLabel('Place', { exact: true }).nth(nth);
const limit = (page: Page, of: string) => page.getByLabel(`Limit of ${of}`, { exact: true });
const pattern = (page: Page) => page.getByLabel('Pattern of the name');
const alarm = (page: Page) => page.locator('.panel [role=alert]');
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true });

/** The last list that was saved. */
const saved = (page: Page) =>
  page.evaluate(() => window.standIn.calls.findLast(([name]) => name === 'saveLimits')?.[1]);
const times = (page: Page) =>
  page.evaluate(() => window.standIn.calls.filter(([name]) => name === 'saveLimits').length);
const kept = (page: Page) =>
  page.evaluate(() => {
    const [, settings] = window.standIn.calls.findLast(([name]) => name === 'save') ?? [];
    return (settings as { assignment: { pattern: string } } | undefined)?.assignment.pattern;
  });

async function limits(page: Page, query = ''): Promise<void> {
  await open(page, query);
  await button(page, 'Settings').click();
  await button(page, 'Limits and names of assignments').click();
  await expect(title(page)).toHaveText('Limits and names');
  await expect(place(page, 5)).toHaveValue('Email');
  await expect(page.locator('.pattern')).toContainText('Looks like');
}

for (const season of ['winter', 'summer']) {
  test(`the limits in ${season} look as they did`, async ({ page }) => {
    await limits(page, `season=${season}`);
    await look(page, `limits-${season}`);
  });
}

for (const size of ['small', 'large'] as const) {
  test(`a wrong limit in the ${size} window looks as it did`, async ({ page }) => {
    await page.setViewportSize(SIZES[size]);
    await limits(page);
    await limit(page, 'Instagram').fill('ten cats');
    await limit(page, 'Instagram').press('Enter');
    await expect(alarm(page)).toBeVisible();
    await look(page, `limits-wrong-${size}`);
  });
}

test('the lower end with an own pattern looks as it did', async ({ page }) => {
  await limits(page);
  await pattern(page).fill('{date} {name} {task}');
  await expect(page.locator('.pattern')).toContainText('Your Name Lab3.zip');
  await page.locator('.panel .scroll').evaluate((it) => it.scrollTo(0, it.scrollHeight));
  await look(page, 'limits-end');
});

// ---- the places ----

test('a limit is kept when the row is left, and counts at once', async ({ page }) => {
  await limits(page);
  await limit(page, 'University portal').fill('15');
  expect(await times(page)).toBe(0);
  await place(page, 1).focus();
  await expect(limit(page, 'University portal')).toHaveValue('15 MB');
  await expect(place(page, 1)).toBeFocused();
  expect(await saved(page)).toContainEqual({
    ...{ name: 'University portal', bytes: 15_000_000, width: null },
  });
  // Looking at a row changes nothing.
  await place(page, 2).focus();
  await place(page, 3).focus();
  expect(await times(page)).toBe(1);

  await button(page, 'Back to the settings').click();
  await expect(title(page)).toHaveText('Settings');
  await page.keyboard.press('Escape');
  await page.getByRole('navigation').getByRole('button', { name: 'Share' }).click();
  await page.evaluate(() => window.standIn.drop('beach.jpg'));
  await expect(page.getByLabel('At most')).toHaveValue('15 MB');
});

test('a place can be added, and taken out, and taken out by mistake', async ({ page }) => {
  await limits(page);
  await button(page, 'Add a place').click();
  await expect(place(page, 6)).toBeFocused();
  await page.keyboard.type('Forum');
  await page.keyboard.press('Tab');
  await page.keyboard.type('2 mb, 1200 px');
  await page.keyboard.press('Enter');
  await expect(limit(page, 'Forum')).toHaveValue('2 MB, 1200 px');
  expect(await saved(page)).toContainEqual({ name: 'Forum', bytes: 2_000_000, width: 1200 });

  await button(page, 'Take out WhatsApp').click();
  await expect(limit(page, 'WhatsApp')).toHaveCount(0);
  // The next row took its place, and with it the focus.
  await expect(button(page, 'Take out Instagram')).toBeFocused();
  expect(await saved(page)).toHaveLength(6);
  await button(page, 'Undo').click();
  await expect(limit(page, 'WhatsApp')).toHaveValue('64 MB');
  expect(await saved(page)).toHaveLength(7);

  await button(page, 'Back to the first list').click();
  await expect(limit(page, 'Forum')).toHaveCount(0);
  await button(page, 'Undo').click();
  await expect(limit(page, 'Forum')).toHaveValue('2 MB, 1200 px');
});

test('an empty row goes away again', async ({ page }) => {
  await limits(page);
  await button(page, 'Add a place').click();
  await button(page, 'Add a place').click();
  await expect(page.locator('.takes li')).toHaveCount(7);
  await place(page, 0).focus();
  await expect(page.locator('.takes li')).toHaveCount(6);
  expect(await times(page)).toBe(0);
});

test('what makes no sense is not kept, and says why', async ({ page }) => {
  await limits(page);
  await limit(page, 'Teams').fill('a lot');
  await limit(page, 'Teams').press('Enter');
  await expect(alarm(page)).toHaveText(
    'Write a size, such as 10 MB, or a width, such as 1080 px. This is not saved yet.',
  );
  await expect(limit(page, 'Teams')).toHaveAttribute('aria-invalid', 'true');
  await expect(limit(page, 'Teams')).toHaveValue('a lot');
  expect(await times(page)).toBe(0);
  await limit(page, 'Teams').fill('250 MB');
  await limit(page, 'Teams').press('Enter');
  await expect(alarm(page)).toHaveCount(0);
  await place(page, 0).fill('');
  await place(page, 0).press('Enter');
  await expect(alarm(page)).toContainText('This limit needs a name.');
  await place(page, 0).fill('teams');
  await place(page, 0).press('Enter');
  await expect(alarm(page)).toContainText('There is a limit with this name.');
});

test('a list that Windows does not keep is not shown as kept', async ({ page }) => {
  await limits(page, 'broken');
  await limit(page, 'Teams').fill('250 MB');
  await limit(page, 'Teams').press('Enter');
  await expect(alarm(page)).toHaveText(
    'The limits could not be saved: the drive is full. This is not saved yet.',
  );
  await expect(limit(page, 'Teams')).toHaveValue('250 MB');
});

test('Esc in a field keeps what was written, and goes back', async ({ page }) => {
  await limits(page);
  await limit(page, 'Email').fill('25 MB');
  await page.keyboard.press('Escape');
  await expect(title(page)).toHaveText('Settings');
  expect(await saved(page)).toContainEqual({ name: 'Email', bytes: 25_000_000, width: null });
});

test('a click right after a mistake still counts', async ({ page }) => {
  await limits(page);
  await limit(page, 'Email').fill('a lot');
  // The message appears above the pattern. The button must not move away before the click.
  await button(page, 'Put in the date').click();
  await expect(pattern(page)).toHaveValue('{id}_{course}_{task}{date}');
  await expect(alarm(page)).toBeVisible();
});

// ---- the name ----

test('a pattern shows what it makes, and counts as soon as it makes a name', async ({ page }) => {
  await limits(page);
  const example = page.locator('.pattern p');
  await expect(example).toHaveText('Looks like 2211043_CSE321_Lab3.zip');
  await pattern(page).fill('{task}');
  await expect(example).toHaveText('Looks like Lab3.zip');
  await pattern(page).press('End');
  await page.keyboard.type(' by ');
  await button(page, 'Put in your name').click();
  await expect(pattern(page)).toBeFocused();
  await page.keyboard.type('!');
  await expect(pattern(page)).toHaveValue('{task} by {name}!');
  await expect(example).toHaveText('Looks like Lab3 by Your Name!.zip');
  expect(await kept(page)).toBe('{task} by {name}!');

  await pattern(page).fill('{task}_{group}');
  await expect(example).toContainText('{group}');
  await expect(pattern(page)).toHaveAttribute('aria-invalid', 'true');
  await pattern(page).fill('');
  await expect(example).toHaveText('The name is empty.');
  expect(await kept(page)).toBe('{task} by {name}!');
  await button(page, 'Back to the first pattern').click();
  await expect(example).toHaveText('Looks like 2211043_CSE321_Lab3.zip');
  await expect(button(page, 'Back to the first pattern')).toHaveCount(0);
});

test('Share and Ctrl K lead here, and back', async ({ page }) => {
  await open(page);
  await page.getByRole('navigation').getByRole('button', { name: 'Share' }).click();
  await page.evaluate(() => window.standIn.drop('beach.jpg'));
  await button(page, 'Change the limits').click();
  await expect(title(page)).toHaveText('Limits and names');
  await limit(page, 'University portal').fill('12 MB');
  await button(page, 'Back to Share').click();
  // The place counts, and it takes something else now.
  await expect(page.getByLabel('At most')).toHaveValue('12 MB');
  await page.keyboard.press('Control+k');
  await page.keyboard.type('limits');
  await page.keyboard.press('Enter');
  await expect(title(page)).toHaveText('Limits and names');
});

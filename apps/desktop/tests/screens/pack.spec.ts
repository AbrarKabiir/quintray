import type { Page } from '@playwright/test';
import type { JobState } from '../../src/core/core';
import type { StandIn } from '../../src/core/stand-in';
import { expect, look, SIZES, test } from './look';

const DESK = 'C:\\Users\\Sam\\Documents\\';
const LAB = 'Lab3';
const DONE: JobState = {
  ...{ is: 'done', path: `${DESK}2211043_CSE321_Lab3.zip`, bytes: 2_100_000 },
  proof: 'Checked. 14 files, 2.1 MB. Unpacked once, and every file is the same as yours.',
  notes: ['5 things were left out.'],
};
const TOO_LARGE: JobState = {
  ...{ is: 'failed', next: 'none', log: '' },
  reason: 'The ZIP is 24.8 MB, and that is too large. The largest files are demo.mp4 (22 MB).',
};

const main = (page: Page) => page.locator('.panel .main');
const title = (page: Page) => page.getByRole('heading', { level: 2 });
const row = (page: Page, name: string) => page.locator('.rows li').filter({ hasText: name });
const field = (page: Page, name: string) => page.getByRole('textbox', { name });
const drop = (page: Page, ...names: string[]) =>
  page.evaluate((n) => window.standIn.dropPapers(...n), names);
const say = (page: Page, state: JobState) =>
  page.evaluate(([n, s]) => window.standIn.say(n, s), [LAB, state] as const);
const asked = (page: Page, what: string): Promise<StandIn['calls']> =>
  page.evaluate((w) => window.standIn.calls.filter(([name]) => name === w), what);
const work = async (page: Page) => ((await asked(page, 'work')).at(-1) as [string, unknown[]])[1];

async function open(page: Page, query = ''): Promise<void> {
  await page.goto(`/?by-hand&${query}`);
  await page.getByRole('navigation').getByRole('button', { name: 'Share' }).click();
  await drop(page, LAB);
  await expect(title(page)).toHaveText('Pack your assignment');
}
/** Everything is filled in. */
async function name(page: Page): Promise<void> {
  await field(page, 'Your id').fill('2211043');
  await field(page, 'Course').fill('CSE321');
  await expect(page.locator('.zip-name')).toHaveText('2211043_CSE321_Lab3.zip');
}

// ---- every state, in both seasons ----

const STATES: Record<string, (page: Page) => Promise<void>> = {
  // A person who does it the first time.
  first: async (page) => {
    await expect(page.locator('.zip-name')).toHaveText('id_course_Lab3.zip');
    await expect(page.locator('.waits')).toHaveText('The name still needs your id.');
  },
  list: async (page) => {
    await name(page);
    await expect(main(page)).toHaveText('Pack 14 files');
  },
  working: async (page) => {
    await name(page);
    await main(page).click();
    await say(page, { is: 'checking' });
    await expect(row(page, 'Lab3.zip')).toContainText('Unpacking it once');
  },
  ready: async (page) => {
    await name(page);
    await main(page).click();
    await say(page, DONE);
    await expect(title(page)).toHaveText('Ready to hand in');
    await expect(page.locator('.weight')).toHaveText('2.1 MB');
  },
  'too-large': async (page) => {
    await name(page);
    await main(page).click();
    await say(page, TOO_LARGE);
    await expect(title(page)).toHaveText('Your assignment is not packed');
  },
};

for (const season of ['winter', 'summer']) {
  for (const [state, reach] of Object.entries(STATES)) {
    test(`${state} in ${season} looks as it did`, async ({ page }) => {
      await open(page, `season=${season}`);
      await reach(page);
      await look(page, `pack-${state}-${season}`);
    });
  }
}

for (const size of ['small', 'large'] as const) {
  test(`the list in the ${size} window looks as it did`, async ({ page }) => {
    await page.setViewportSize(SIZES[size]);
    await open(page);
    await name(page);
    await page.getByRole('button', { name: 'Put back .env' }).click();
    await page.locator('.along summary').click();
    await page.locator('.scroll').evaluate((part) => part.scrollTo(0, 260));
    await expect(main(page)).toBeInViewport({ ratio: 1 });
    await look(page, `pack-list-${size}`);
  });
}

// ---- the name ----

test('the name follows the pattern, and the id is remembered', async ({ page }) => {
  await open(page, 'pattern={task} by {name}');
  await expect(field(page, 'Your id')).toHaveCount(0);
  // The folder has the name of the task already.
  await expect(field(page, 'Task')).toHaveValue(LAB);
  await field(page, 'Your name').fill('Sam');
  await expect(page.locator('.zip-name')).toHaveText('Lab3 by Sam.zip');
  expect((await asked(page, 'save')).at(-1)?.[1]).toMatchObject({ assignment: { name: 'Sam' } });
});

test('nothing is packed before the name is complete', async ({ page }) => {
  await open(page, 'id=2211043');
  await expect(page.locator('.waits')).toHaveText('The name still needs your course.');
  await main(page).click({ force: true });
  expect(await asked(page, 'work')).toHaveLength(0);
  await field(page, 'Course').fill('CSE321');
  await field(page, 'Course').press('Enter');
  await expect(title(page)).toHaveText('Packing your assignment');
  expect(await work(page)).toMatchObject([
    {
      paths: [DESK + LAB],
      work: { does: 'pack', name: '2211043_CSE321_Lab3', putBack: [], most: 10_000_000 },
    },
  ]);
});

// ---- the list ----

test('something can be put back and left out again, but not what leads elsewhere', async ({
  page,
}) => {
  await open(page, 'id=1');
  await field(page, 'Course').fill('C');
  await expect(row(page, 'data')).toContainText('This only points to another place.');
  await expect(page.getByRole('button', { name: 'Put back data' })).toHaveCount(0);
  await expect(row(page, 'bin')).toContainText('31 files, 48 MB.');
  await page.getByRole('button', { name: 'Put back src\\cloud.ts' }).click();
  await expect(row(page, 'cloud.ts')).toContainText('Comes along, because you said so.');
  await expect(main(page)).toHaveText('Pack 15 files');
  await expect(page.locator('.panel [role=status]')).toHaveText('cloud.ts comes along now.');
  await page.getByRole('button', { name: 'Put back .env' }).click();
  await page.getByRole('button', { name: 'Leave out src\\cloud.ts' }).click();
  await expect(row(page, 'cloud.ts')).toContainText('Amazon');
  await page.getByLabel('At most').selectOption('Any size');
  await main(page).click();
  expect(await work(page)).toMatchObject([{ work: { putBack: ['.env'], most: null } }]);
});

test('an empty or a missing folder says so', async ({ page }) => {
  await open(page, 'id=1');
  await drop(page, 'empty');
  await expect(page.locator('.waits')).toHaveText('Nothing is left to pack.');
  await drop(page, 'gone');
  await expect(page.locator('.waits')).toHaveText('This folder is not there any more.');
});

test('a folder that is no assignment gives its files', async ({ page }) => {
  await open(page);
  await page.getByRole('button', { name: 'This is no assignment' }).click();
  await expect(title(page)).toHaveText('Bring something to send');
  await expect(page.locator('.left-out')).toContainText('it is a folder');
});

// ---- the work ----

test('packing can be stopped, and what is dropped meanwhile waits', async ({ page }) => {
  await open(page, 'id=1&slow-stop');
  await field(page, 'Course').fill('C');
  await main(page).click();
  await say(page, { is: 'running', share: 0.3 });
  await drop(page, 'final-report.pdf');
  await expect(title(page)).toHaveText('Packing your assignment');
  await main(page).click();
  await expect(main(page)).toHaveText('Stopping');
  expect(await asked(page, 'cancel')).toHaveLength(1);
  await say(page, { is: 'cancelled' });
  await expect(title(page)).toHaveText('Stopped');
  await page.getByRole('button', { name: 'Leave it' }).click();
  await expect(title(page)).toHaveText('Make your PDF fit');
});

test('afterwards it can be found, packed again, or left', async ({ page }) => {
  await open(page);
  await STATES.ready?.(page);
  await page.getByRole('button', { name: 'Show 2211043_CSE321_Lab3.zip' }).click();
  expect(await asked(page, 'show')).toEqual([['show', `${DESK}2211043_CSE321_Lab3.zip`]]);
  await page.getByRole('button', { name: 'Pack it again' }).click();
  await expect(main(page)).toHaveText('Pack 14 files');
  await main(page).click();
  await say(page, TOO_LARGE);
  await main(page).click();
  // Back to the list, where something can be left out.
  await expect(title(page)).toHaveText('Pack your assignment');
  await main(page).click();
  await say(page, DONE);
  await main(page).click();
  await expect(title(page)).toHaveText('Bring something to send');
  await expect(main(page)).toBeFocused();
});

test('a folder that may not be written to can be changed', async ({ page }) => {
  await open(page);
  await name(page);
  await main(page).click();
  const reason = 'Quintray may not save into this folder.';
  await say(page, { is: 'failed', reason, next: 'other-folder', log: '' });
  await page.getByRole('button', { name: 'Save elsewhere' }).click();
  await expect(title(page)).toHaveText('Packing your assignment');
  expect(await work(page)).toMatchObject([{ folder: 'D:\\New files', work: { does: 'pack' } }]);
});

test('Ctrl K and the empty room lead to it', async ({ page }) => {
  await page.goto('/?by-hand');
  await expect(title(page)).toHaveText('Bring something in');
  await page.keyboard.press('Control+k');
  await page.keyboard.type('assignment');
  await page.keyboard.press('Enter');
  await expect(title(page)).toHaveText('Pack your assignment');
  await page.getByRole('button', { name: 'Leave it' }).click();
  await page.getByRole('button', { name: 'Pack an assignment' }).click();
  await expect(title(page)).toHaveText('Pack your assignment');
  // Anywhere else, a folder is only a way to bring many files.
  await page.getByRole('navigation').getByRole('button', { name: 'Convert' }).click();
  await drop(page, LAB);
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Convert');
});

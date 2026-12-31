import type { Page } from '@playwright/test';
import type { JobState } from '../../src/core/core';
import type { StandIn } from '../../src/core/stand-in';
import { expect, look, SIZES, test } from './look';

const [REPORT, BEACH, FILM, SMALL] = ['final-report.pdf', 'beach.jpg', 'defence.mp4', 'cover.pdf'];

const DESK = 'C:\\Users\\Sam\\Documents\\';
const done = (name: string, bytes: number, proof: string, ...notes: string[]): JobState => ({
  ...{ is: 'done', path: DESK + name, bytes, proof, notes },
});
const FITS = done(
  'final-report small.pdf',
  9_800_000,
  '9.8 MB instead of 48.2 MB. Every page compared with the original.',
  'Photos have 150 dots per inch now.',
);
const CANNOT: JobState = {
  ...{ is: 'failed', next: 'smallest', smallest: 12_400_000, log: '' },
  reason: 'It cannot get that small. The smallest Quintray can make is 12.4 MB.',
};
const FINE: JobState = {
  ...{ is: 'failed', next: 'none', fine: true, log: '' },
  reason: 'There is no place, time or camera in this file.',
};

const main = (page: Page) => page.locator('.panel .main');
const title = (page: Page) => page.getByRole('heading', { level: 2 });
const row = (page: Page, name: string) => page.getByRole('listitem').filter({ hasText: name });
const place = (page: Page, name: string) => page.getByRole('radio', { name });
const field = (page: Page) => page.getByRole('textbox', { name: 'At most' });
const slider = (page: Page) => page.getByRole('slider', { name: 'Limit' });

/** What the core would tell the page. */
const core = (page: Page) => ({
  drop: (...names: string[]) => page.evaluate((n) => window.standIn.dropPapers(...n), names),
  say: (name: string, state: JobState) =>
    page.evaluate(([n, s]) => window.standIn.say(n, s), [name, state] as const),
  asked: (what: string): Promise<StandIn['calls']> =>
    page.evaluate((w) => window.standIn.calls.filter(([name]) => name === w), what),
});
/** The work that the page has asked for last. */
const work = async (page: Page) => {
  const asked = (await core(page).asked('work')) as [string, unknown[]][];
  return asked.at(-1)?.[1];
};

const room = (page: Page, name: string) =>
  page.getByRole('navigation').getByRole('button', { name }).click();

async function open(page: Page, query = ''): Promise<void> {
  await page.goto(`/?by-hand&${query}`);
  await room(page, 'Share');
  await expect(title(page)).toHaveText('Bring something to send');
}

async function bring(page: Page, ...names: string[]): Promise<void> {
  await core(page).drop(...names);
  await expect(title(page)).toHaveText(/ fit$/);
  await expect(place(page, 'University portal')).toBeChecked();
}

// ---- every state, in both seasons ----

const STATES: Record<string, (page: Page) => Promise<void>> = {
  limit: async (page) => {
    await bring(page, REPORT);
    await expect(main(page)).toHaveText('Make it fit');
  },
  shrinking: async (page) => {
    await bring(page, REPORT);
    await main(page).click();
    await core(page).say(REPORT, { is: 'running', share: 0.43 });
    await expect(title(page)).toHaveText('Making it fit');
  },
  ready: async (page) => {
    await bring(page, REPORT);
    await main(page).click();
    await core(page).say(REPORT, FITS);
    await expect(title(page)).toHaveText('Ready to send');
    await expect(page.locator('.weight')).toHaveText('9.8 MB');
  },
  cannot: async (page) => {
    await bring(page, REPORT);
    await main(page).click();
    await core(page).say(REPORT, CANNOT);
    await expect(title(page)).toHaveText('It cannot get that small');
    await expect(main(page)).toHaveText('Save it with 12.4 MB');
  },
};

for (const season of ['winter', 'summer']) {
  for (const [name, reach] of Object.entries(STATES)) {
    test(`${name} in ${season} looks as it did`, async ({ page }) => {
      await open(page, `season=${season}`);
      await reach(page);
      await look(page, `share-${name}-${season}`);
    });
  }
}

const MANY = Array.from({ length: 9 }, (_, i) => `IMG_20${i + 10}.jpg`);
for (const size of ['small', 'large'] as const) {
  test(`many files in the ${size} window look as they did`, async ({ page }) => {
    await page.setViewportSize(SIZES[size]);
    await open(page);
    await bring(page, BEACH, REPORT, FILM, SMALL, ...MANY, 'talk.mp3', 'letter.docx');
    await expect(page.locator('.left-out')).toContainText('talk.mp3, because it belongs in Conv');
    await expect(main(page)).toHaveText('Make 3 of 13 fit');
    await expect(main(page)).toBeInViewport({ ratio: 1 });
    await look(page, `share-many-${size}`);
  });
}

test('several that ended differently look as they did', async ({ page }) => {
  await open(page);
  await bring(page, REPORT, BEACH, FILM);
  await main(page).click();
  await core(page).say(REPORT, FITS);
  await core(page).say(BEACH, FINE);
  await core(page).say(FILM, {
    ...{ is: 'failed', next: 'smallest', smallest: 31_000_000, log: '' },
    reason: 'It cannot get that small. The smallest Quintray can make is 31 MB.',
  });
  await expect(title(page)).toHaveText('2 of 3 are ready');
  await expect(row(page, BEACH)).toContainText('camera in this file. Send it as it is.');
  await look(page, 'share-mixed');
  await page.getByRole('button', { name: 'Save it with 31 MB' }).click();
  expect(await work(page)).toMatchObject([
    { paths: [DESK + FILM], work: { does: 'fit', orSmallest: true } },
  ]);
});

// ---- choosing the limit ----

test('a place, the field and the slider are three ways to say the same', async ({ page }) => {
  await open(page);
  await bring(page, REPORT, BEACH);
  await expect(field(page)).toHaveValue('10 MB');
  await place(page, 'Email').click();
  await expect(field(page)).toHaveValue('20 MB');
  await expect(slider(page)).toHaveAttribute('aria-valuetext', '20 MB');
  await slider(page).press('ArrowRight');
  await expect(field(page)).toHaveValue('25 MB');
  await expect(page.locator('.places :checked')).toHaveCount(0);
  await field(page).fill('100mb');
  // It is known by its size, whoever has written it.
  await expect(place(page, 'Teams')).toBeChecked();
  await field(page).blur();
  await expect(field(page)).toHaveValue('100 MB');
  await place(page, 'Instagram').click();
  await expect(field(page)).toHaveValue('1080 px');
  await expect(slider(page)).toHaveAttribute('aria-valuetext', 'any size');
  await main(page).click();
  expect(await work(page)).toMatchObject([
    { paths: [DESK + BEACH], work: { limit: { name: 'Instagram', bytes: null, width: 1080 } } },
  ]);
  // Nothing can be done about the width of a PDF, and it is not sent for nothing.
  await expect(row(page, REPORT)).toContainText('Send it as it is.');
});

test('a limit that makes no sense stops nobody from trying again', async ({ page }) => {
  await open(page);
  await bring(page, REPORT);
  await field(page).fill('ten');
  await expect(page.locator('.waits')).toContainText('Write a size, such as 10 MB');
  await field(page).blur();
  // What was written stays, so it can be put right.
  await expect(field(page)).toHaveValue('ten');
  await main(page).click({ force: true });
  expect(await core(page).asked('work')).toHaveLength(0);
  await field(page).fill('5');
  await expect(page.locator('.waits')).toHaveCount(0);
  await field(page).press('Enter');
  expect(await work(page)).toMatchObject([{ work: { limit: { bytes: 5_000_000, width: null } } }]);
});

test('a file that fits needs nothing, but a photo can lose its place', async ({ page }) => {
  await open(page);
  await bring(page, SMALL);
  await expect(row(page, SMALL)).toContainText('84 KB, fits already');
  await expect(page.locator('.waits')).toHaveText('It fits already. Send it as it is.');
  // A PDF knows no place, so there is no switch for it.
  await expect(page.getByRole('switch')).toHaveCount(0);
  await core(page).drop('IMG_7.jpg');
  await expect(main(page)).toHaveText('Take the place out of 1 of 2');
  await page.getByRole('switch', { name: 'Take out where it was made' }).click();
  await expect(page.locator('.waits')).toHaveText('They all fit already. Send them as they are.');
  await page.getByRole('switch').click();
  await main(page).click();
  expect(await work(page)).toMatchObject([
    { paths: [`${DESK}IMG_7.jpg`], work: { does: 'fit', clean: true } },
  ]);
});

// ---- the work ----

test('the smallest one is saved only after a yes', async ({ page }) => {
  await open(page);
  await STATES.cannot?.(page);
  expect(await core(page).asked('work')).toHaveLength(1);
  await main(page).click();
  expect(await work(page)).toMatchObject([{ work: { orSmallest: true } }]);
  await expect(title(page)).toHaveText('Making it fit');
  await core(page).say(REPORT, { ...FITS, bytes: 12_400_000 } as JobState);
  await expect(title(page)).toHaveText('Ready to send');
});

test('the same file can go to another place', async ({ page }) => {
  await open(page);
  await STATES.ready?.(page);
  await page.getByRole('button', { name: 'Show final-report small.pdf' }).click();
  expect(await core(page).asked('show')).toEqual([['show', `${DESK}final-report small.pdf`]]);
  await page.getByRole('button', { name: 'Choose another limit' }).click();
  await expect(title(page)).toHaveText('Make your PDF fit');
  await expect(row(page, REPORT)).toBeVisible();
  await main(page).click();
  await core(page).say(REPORT, FITS);
  await main(page).click();
  await expect(title(page)).toHaveText('Bring something to send');
  await expect(main(page)).toBeFocused();
});

test('a full or locked folder can be changed', async ({ page }) => {
  await open(page);
  await bring(page, REPORT);
  await main(page).click();
  const reason = 'Quintray may not save into this folder.';
  await core(page).say(REPORT, { is: 'failed', reason, next: 'other-folder', log: '' });
  await page.getByRole('button', { name: 'Save elsewhere' }).click();
  await expect(row(page, REPORT)).toContainText('Waiting for its turn');
  expect(await work(page)).toMatchObject([{ folder: 'D:\\New files', work: { does: 'fit' } }]);
});

test('stopping one or all, and work that cannot start', async ({ page }) => {
  await open(page);
  await bring(page, REPORT, FILM);
  await main(page).click();
  await core(page).say(REPORT, { is: 'running', share: 0.2 });
  await page.getByRole('button', { name: `Stop ${REPORT}` }).click();
  await expect(row(page, REPORT)).toContainText('Stopped. Your original is safe.');
  await main(page).click();
  await expect(title(page)).toHaveText('Stopped');
  await open(page, 'broken');
  await bring(page, REPORT);
  await main(page).click();
  await expect(row(page, REPORT)).toContainText('Not saved. The work could not start.');
});

test('it goes on while another room is open, and files find their way', async ({ page }) => {
  await open(page);
  await bring(page, REPORT);
  await main(page).click();
  await room(page, 'Convert');
  await core(page).say(REPORT, FITS);
  await room(page, 'Share');
  await expect(title(page)).toHaveText('Ready to send');
  // A sound cannot be made to fit, but it can be converted.
  await core(page).drop('talk.mp3');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Convert');
});

test('Ctrl K opens the room with the right thing chosen', async ({ page }) => {
  await open(page);
  await room(page, 'Convert');
  await page.keyboard.press('Control+k');
  await page.keyboard.type('gps');
  await page.keyboard.press('Enter');
  await expect(row(page, REPORT)).toBeVisible();
  await expect(field(page)).toHaveValue('any size');
  await expect(title(page)).toHaveText('Get your PDF ready');
  await expect(page.locator('.waits')).toHaveText('Choose a limit first.');
});

// ---- by keyboard, and for ears ----

test('everything works by keyboard', async ({ page }) => {
  await open(page);
  await main(page).focus();
  await page.keyboard.press('Enter');
  await expect(place(page, 'University portal')).toBeChecked();
  await core(page).drop(BEACH);
  await place(page, 'University portal').focus();
  await page.keyboard.press('ArrowRight');
  await expect(place(page, 'WhatsApp')).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(field(page)).toBeFocused();
  await page.keyboard.type('8 mb');
  await page.keyboard.press('Tab');
  await expect(slider(page)).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Space');
  await expect(page.getByRole('switch')).toHaveAttribute('aria-checked', 'false');
  await main(page).focus();
  await page.keyboard.press('Enter');
  expect(await work(page)).toMatchObject([
    { work: { limit: { bytes: 8_000_000 }, clean: false } },
    { work: { limit: { bytes: 8_000_000 }, clean: false } },
  ]);
  await expect(main(page)).toBeFocused();
});

test('each change is read aloud once, and the size with it', async ({ page }) => {
  await open(page);
  const heard = page.locator('.panel [role=status]');
  await bring(page, REPORT, BEACH);
  await main(page).click();
  await expect(heard).toHaveText('Making them fit');
  await core(page).say(BEACH, FINE);
  await expect(heard).toHaveText(
    'beach.jpg: There is no place, time or camera in this file. Send it as it is.',
  );
  await core(page).say(REPORT, FITS);
  await expect(heard).toHaveText('Both files are ready');
  await page.getByRole('button', { name: 'Choose another limit' }).click();
  await page.getByRole('button', { name: 'Remove beach.jpg' }).click();
  await main(page).click();
  await core(page).say(REPORT, FITS);
  await expect(heard).toHaveText('Ready to send. 9.8 MB');
});

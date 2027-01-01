import type { Page } from '@playwright/test';
import type { JobState } from '../../src/core/core';
import { expect, look, test } from './look';

const house = (page: Page) =>
  page.evaluate(() => {
    const { house } = Reflect.get(window, 'quintray') as typeof import('../../src/stats').stats;
    return { ...house, rests: house.frames > 0 && !house.asked && !house.moving };
  });
/** Waits for the house, because it draws a moment after the panel has changed. */
const deskOf = (page: Page) =>
  expect.poll(async () => {
    const { rests, desk } = await house(page);
    return rests ? desk : null;
  });

async function drop(page: Page, names: string[], query = ''): Promise<void> {
  await page.goto(`/?by-hand&microsoft=yes&${query}`);
  await expect(page.getByRole('heading', { level: 2 })).toHaveText('Bring something in');
  await page.evaluate((all) => window.standIn.dropPapers(...all), names);
  await expect(page.locator('.offers')).toBeVisible();
}
const want = (page: Page, name: string) => page.getByRole('radio', { name, exact: true }).click();
const work = async (page: Page) => {
  await page.locator('.panel .main').click();
  await page.evaluate(() => window.standIn.finish());
};
const THREE = ['cover.pdf', 'lab-report.pdf', 'appendix.pdf'];

test('the desk shows the real papers, and blank ones while there are none', async ({ page }) => {
  await page.goto('/?by-hand&microsoft=yes');
  await page.getByRole('button', { name: 'Documents', exact: true }).click();
  await deskOf(page).toMatchObject({ papers: ['', ''] });
  await page.evaluate(() => window.standIn.dropPapers('lab-report.pdf'));
  await expect(page.locator('.offers')).toBeVisible();
  await deskOf(page).toMatchObject({ papers: ['PDF lab-report'] });
  await work(page);
  await expect(page.locator('.report')).toBeVisible();
  await deskOf(page).toMatchObject({ papers: ['PDF lab-report', 'DOCX lab-report'] });
});

for (const season of ['winter', 'summer']) {
  test(`three PDFs become one in ${season}`, async ({ page }) => {
    await drop(page, THREE, `season=${season}`);
    await deskOf(page).toEqual({
      papers: ['PDF cover', 'PDF lab-report', 'PDF appendix'],
      bound: false,
      open: false,
    });
    await look(page, `scene-to-join-${season}`);
    await work(page);
    await expect(page.getByRole('heading', { level: 2 })).toHaveText('Your PDF is ready');
    await deskOf(page).toMatchObject({ bound: true });
    await look(page, `scene-joined-${season}`);
  });
}

test('the scanner opens for a scan, and closes again', async ({ page }) => {
  await drop(page, ['scan-03.pdf']);
  await want(page, 'Read a scan');
  await deskOf(page).toMatchObject({ papers: ['SCAN scan-03'], open: true });
  await work(page);
  await expect(page.locator('.reading')).toBeVisible();
  await deskOf(page).toMatchObject({ papers: ['SCAN scan-03', expect.stringMatching(/^TEXT/)] });
  await look(page, 'scene-scan');
  await page.getByRole('button', { name: 'Do something else' }).click();
  await want(page, 'Split');
  await deskOf(page).toMatchObject({ open: false });
});

/** Writes down the most that one frame has drawn, from now on. */
const mostOf = (page: Page) =>
  page.evaluateHandle(() => {
    const { house } = Reflect.get(window, 'quintray') as typeof import('../../src/stats').stats;
    const most = { calls: 0, triangles: 0 };
    const watch = () => {
      most.calls = Math.max(most.calls, house.calls);
      most.triangles = Math.max(most.triangles, house.triangles);
      requestAnimationFrame(watch);
    };
    watch();
    return most;
  });
const isWithinBudget = async (page: Page, seen: Awaited<ReturnType<typeof mostOf>>) => {
  const most = await seen.jsonValue();
  expect(most.calls).toBeGreaterThan(20);
  expect(most.calls).toBeLessThanOrEqual(100);
  expect(most.triangles).toBeLessThanOrEqual(100_000);
  const { frames } = await house(page);
  await page.waitForTimeout(600);
  expect((await house(page)).frames).toBe(frames);
};

test('what moves stays within the budget, and comes to rest', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await drop(page, THREE);
  const most = await mostOf(page);
  await work(page);
  await page.getByRole('button', { name: 'Do something else' }).click();
  await want(page, 'Read a scan');
  await deskOf(page).toMatchObject({ open: true });
  await isWithinBudget(page, most);
});

// ---- the post room ----

const send = async (page: Page, ...names: string[]) => {
  await page.goto('/?by-hand&id=2211043');
  await page.getByRole('navigation').getByRole('button', { name: 'Share' }).click();
  await scaleOf(page).toEqual({ number: '', size: 0.38, needle: 0, stamped: false });
  await page.evaluate((all) => window.standIn.dropPapers(...all), names);
};
/** In motion it takes as many frames as it takes, and a busy PC draws few of them. */
const scaleOf = (page: Page) =>
  expect.poll(
    async () => {
      const { rests, scale } = await house(page);
      return rests ? scale : null;
    },
    { timeout: 20_000 },
  );
const say = (page: Page, name: string, state: JobState) =>
  page.evaluate(([n, s]) => window.standIn.say(n, s), [name, state] as const);
const small: JobState = {
  ...{ is: 'done', path: 'C:\\Users\\Sam\\Desktop\\beach (small).jpg', proof: 'Checked.' },
  ...{ notes: [], bytes: 9_600_000 },
};

test('the parcel follows the limit, and has no number before there is a file', async ({ page }) => {
  await send(page, 'beach.jpg');
  await scaleOf(page).toMatchObject({ number: '10 MB', needle: 0.5, stamped: false });
  const { size } = (await house(page)).scale;
  await page.getByRole('radio', { name: 'WhatsApp' }).click();
  await scaleOf(page).toMatchObject({ number: '64 MB' });
  expect((await house(page)).scale.size).toBeGreaterThan(size);
  await page.getByRole('radio', { name: 'Instagram' }).click();
  await scaleOf(page).toMatchObject({ number: '1080 px' });
  await look(page, 'scene-parcel');
});

test('what fits gets its tick, and the plane lifts off', async ({ page }) => {
  await send(page, 'beach.jpg');
  await page.locator('.panel .main').click();
  await scaleOf(page).toMatchObject({ number: '10 MB', stamped: false });
  await say(page, 'beach.jpg', small);
  await scaleOf(page).toMatchObject({ number: '9.6 MB', stamped: true });
  await look(page, 'scene-parcel-fits');
  await page.locator('.panel .main').click();
  await scaleOf(page).toEqual({ number: '', size: 0.38, needle: 0, stamped: false });
});

test('what cannot get that small has its needle beyond the mark, and no tick', async ({ page }) => {
  await send(page, 'final-report.pdf');
  await page.locator('.panel .main').click();
  const reason = 'It cannot get that small.';
  await say(page, 'final-report.pdf', {
    ...{ is: 'failed', reason, next: 'smallest', log: '', smallest: 32_400_000 },
  });
  await scaleOf(page).toMatchObject({ number: '32.4 MB', stamped: false });
  expect((await house(page)).scale.needle).toBeGreaterThan(0.6);
  await look(page, 'scene-parcel-heavy');
});

test('an assignment stands on the same scale', async ({ page }) => {
  await send(page, 'Lab3');
  await scaleOf(page).toMatchObject({ number: '10 MB', stamped: false });
});

test('the parcel stays within the budget, and comes to rest', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await send(page, 'beach.jpg');
  const most = await mostOf(page);
  await page.getByRole('radio', { name: 'WhatsApp' }).click();
  await page.locator('.panel .main').click();
  await say(page, 'beach.jpg', small);
  await scaleOf(page).toMatchObject({ number: '9.6 MB', stamped: true });
  await isWithinBudget(page, most);
});

// ---- the library ----

const libraryOf = (page: Page) =>
  expect.poll(
    async () => {
      const { rests, library } = await house(page);
      return rests ? library : null;
    },
    { timeout: 20_000 },
  );
const ask = async (page: Page, words: string) => {
  await page.getByLabel('Search your files').fill(words);
};
const enter = async (page: Page) => {
  await page.goto('/?by-hand');
  await page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
  await libraryOf(page).toEqual({ word: '', lens: [0.5, 0.5], books: 0 });
};

test('a word that was found stands in the book, below the glass', async ({ page }) => {
  await enter(page);
  await ask(page, 'deadlock');
  await libraryOf(page).toMatchObject({ word: 'deadlock', books: 3 });
  const { lens } = (await house(page)).library;
  expect(lens).not.toEqual([0.5, 0.5]);
  await look(page, 'scene-found');
  // One file is one book. A word that nobody wrote does not stand in it.
  await ask(page, 'subnets');
  await libraryOf(page).toMatchObject({ word: 'subnets', books: 1 });
  await ask(page, 'dedlock');
  await libraryOf(page).toEqual({ word: '', lens: [0.5, 0.5], books: 0 });
});

test('Bangla stands in the book too', async ({ page }) => {
  await enter(page);
  await ask(page, 'ডেডলক');
  await libraryOf(page).toMatchObject({ word: 'ডেডলক', books: 1 });
  await look(page, 'scene-found-bangla');
});

test('the library stays within the budget, and comes to rest', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await enter(page);
  const most = await mostOf(page);
  await ask(page, 'deadlock');
  await libraryOf(page).toMatchObject({ books: 3 });
  await isWithinBudget(page, most);
});

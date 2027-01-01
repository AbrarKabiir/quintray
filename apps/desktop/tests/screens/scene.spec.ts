import type { Page } from '@playwright/test';
import type { JobState } from '../../src/core/core';
import { expect, look, test } from './look';

const house = (page: Page) =>
  page.evaluate(() => {
    const { house } = Reflect.get(window, 'quintray') as typeof import('../../src/stats').stats;
    return { ...house, rests: house.frames > 0 && !house.asked && !house.moving };
  });
/** Waits for the house, because it draws a moment after the panel has changed. */
const deskOf = (page: Page, timeout = 5_000) =>
  expect.poll(
    async () => {
      const { rests, desk } = await house(page);
      return rests ? desk : null;
    },
    { timeout },
  );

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

test('at rest the shadows are given back, and the next frame has them again', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Study', exact: true }).click();
  const shadows = () => page.evaluate(() => Reflect.get(window, 'quintray').house.shadows);
  await expect.poll(shadows).toBe(true);
  await expect.poll(shadows, { timeout: 10_000 }).toBe(false);
  for (const name of ['Find', 'Study']) {
    await page.getByRole('button', { name, exact: true }).click();
    await expect.poll(shadows).toBe(true);
  }
  await look(page, 'shell-study-winter');
});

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
  // In motion, and beside two other windows, this takes five seconds or a little more.
  await deskOf(page, 20_000).toMatchObject({ open: true });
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

// ---- the attic ----

const atticOf = (page: Page) =>
  expect.poll(
    async () => {
      const { rests, attic } = await house(page);
      return rests ? attic : null;
    },
    { timeout: 20_000 },
  );
const climb = async (page: Page, query = '') => {
  await page.goto(`/?by-hand&${query}`);
  await page.getByRole('navigation').getByRole('button', { name: 'Study' }).click();
  await expect(page.getByRole('radio', { name: 'Today' })).toBeChecked();
};
const reply = async (page: Page, answer: string) => {
  await page.getByLabel('Your answer').fill(answer);
  await page.getByLabel('Your answer').press('Enter');
  await expect(page.locator('.grades')).toBeVisible();
};

for (const season of ['winter', 'summer']) {
  test(`the question stands on the board, then the way to the answer, in ${season}`, async ({
    page,
  }) => {
    await climb(page, `season=${season}`);
    await atticOf(page).toMatchObject({ answer: '', hand: 3, pile: 0, turned: false });
    const question = await page.locator('.question').innerText();
    expect((await house(page)).attic.board).toBe(question);
    await look(page, `scene-asked-${season}`);
    await reply(page, '192.168.10.64');
    await atticOf(page).toMatchObject({ answer: '192.168.10.64 /26', hand: 3, turned: true });
    await look(page, `scene-answered-${season}`);
  });
}

test('answered cards go on the pile, and one that was not known does not', async ({ page }) => {
  await climb(page);
  await reply(page, '192.168.10.64');
  await page.keyboard.press('3');
  await atticOf(page).toMatchObject({ hand: 2, pile: 1, turned: false });
  await page.locator('.panel .main').click();
  await expect(page.locator('.grades')).toBeVisible();
  await page.keyboard.press('1');
  await expect(page.locator('.grades')).toHaveCount(0);
  await atticOf(page).toMatchObject({ hand: 2, pile: 1, turned: false });
});

test('an answer that is taken back puts its card back too', async ({ page }) => {
  await climb(page);
  await reply(page, '192.168.10.64');
  await page.keyboard.press('3');
  await atticOf(page).toMatchObject({ hand: 2, pile: 1 });
  await page.getByRole('button', { name: 'Take the last answer back' }).click();
  await atticOf(page).toMatchObject({ hand: 3, pile: 0, turned: false });
});

test('the last answer of the day ends on the board, and an empty attic asks', async ({ page }) => {
  await climb(page, 'study=done');
  await atticOf(page).toMatchObject({ hand: 0, pile: 3 });
  expect((await house(page)).attic.board).toMatch(/^Done for today/);
  await look(page, 'scene-done');
  await climb(page, 'study=none');
  await atticOf(page).toMatchObject({ board: 'What do you want to remember?', hand: 0, pile: 0 });
  await look(page, 'scene-no-cards');
});

test('typing an answer draws nothing', async ({ page }) => {
  await climb(page);
  await atticOf(page).toMatchObject({ hand: 3 });
  const before = (await house(page)).frames;
  await page.getByLabel('Your answer').pressSequentially('192.168.10.64');
  expect((await house(page)).frames).toBe(before);
});

test('the cap flies once, within the budget, and comes to rest', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await climb(page);
  await atticOf(page).toMatchObject({ hand: 3 });
  const most = await mostOf(page);
  for (let left = 3; left > 0; left--) {
    await page.locator('.panel .main').click();
    await expect(page.locator('.grades')).toBeVisible();
    await page.keyboard.press('4');
    await expect(page.locator('.grades')).toHaveCount(0);
  }
  await atticOf(page).toMatchObject({ hand: 0, pile: 3 });
  expect((await house(page)).attic.flights).toBe(1);
  await isWithinBudget(page, most);
});

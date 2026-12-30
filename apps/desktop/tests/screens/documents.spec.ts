import type { Page } from '@playwright/test';
import type { JobState } from '../../src/core/core';
import type { StandIn } from '../../src/core/stand-in';
import { expect, look, SIZES, test } from './look';

const [REPORT, COVER, SCAN, LETTER] = ['lab-report.pdf', 'cover.pdf', 'scan-03.pdf', 'letter.docx'];
const THREE = [COVER, REPORT, 'appendix.pdf'] as const;

const DESK = 'C:\\Users\\Sam\\Documents\\';
const done = (name: string, proof: string, ...notes: string[]): JobState => ({
  ...{ is: 'done', path: DESK + name, proof, notes },
});
const JOINED = done('cover and 2 more.pdf', '41 pages, each like its original.');
const IS_SCAN: JobState = {
  is: 'failed',
  reason: 'This PDF is a scan. It has pictures of pages, and no words.',
  next: 'read-scan',
  log: '',
};

const main = (page: Page) => page.locator('.panel .main');
const title = (page: Page) => page.getByRole('heading', { level: 2 });
const row = (page: Page, name: string) => page.getByRole('listitem').filter({ hasText: name });
const offer = (page: Page, name: string) => page.getByRole('radio', { name, exact: true });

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

async function open(page: Page, query = ''): Promise<void> {
  await page.goto(`/?by-hand&${query}`);
  await page.getByRole('navigation').getByRole('button', { name: 'Documents' }).click();
  await expect(title(page)).toHaveText('Bring your papers in');
}

async function bring(page: Page, ...names: string[]): Promise<void> {
  await core(page).drop(...names);
  await expect(title(page)).toHaveText(/^What do/);
  await expect(page.locator('.panel')).not.toContainText('Looking inside');
}

// ---- every state, in both seasons ----

const STATES: Record<string, (page: Page) => Promise<void>> = {
  'one-pdf': async (page) => {
    await bring(page, REPORT);
    await expect(main(page)).toHaveText('Turn it into Word');
  },
  order: async (page) => {
    await bring(page, ...THREE);
    await expect(main(page)).toHaveText('Join into one PDF, 41 pages');
  },
  'pick-a-scan': async (page) => {
    await bring(page, SCAN);
    await expect(offer(page, 'Read a scan')).toBeChecked();
    await expect(main(page)).toHaveText('Read it');
  },
  'ask-office': async (page) => {
    await bring(page, REPORT);
    await main(page).click();
    await expect(title(page)).toHaveText('May Quintray use Word?');
  },
  working: async (page) => {
    await bring(page, REPORT, COVER);
    await offer(page, 'Shrink').click();
    await main(page).click();
    await core(page).say(REPORT, { is: 'running', share: 0.43 });
    await expect(title(page)).toHaveText('Making them smaller');
  },
  'word-at-work': async (page) => {
    await page.evaluate(() => window.standIn.dropPapers('lab-report.pdf'));
    await main(page).click();
    await page.getByRole('button', { name: 'Yes, use it' }).click();
    await core(page).say(REPORT, { is: 'running', share: 0 });
    await expect(row(page, REPORT)).toContainText('Word is at work. It cannot say how far it is.');
    // A bar that does not move would be a lie.
    await expect(page.getByRole('progressbar')).toHaveCount(0);
  },
  joined: async (page) => {
    await bring(page, ...THREE);
    await main(page).click();
    await core(page).say(COVER, JOINED);
    await expect(title(page)).toHaveText('Your PDF is ready');
  },
};

for (const season of ['winter', 'summer']) {
  for (const [name, reach] of Object.entries(STATES)) {
    test(`${name} in ${season} looks as it did`, async ({ page }) => {
      await open(page, `season=${season}`);
      await reach(page);
      await look(page, `papers-${name}-${season}`);
    });
  }
}

test('splitting looks as it did', async ({ page }) => {
  await open(page);
  await bring(page, REPORT);
  await offer(page, 'Split').click();
  await page.getByRole('textbox', { name: /Pages of each part/ }).fill('1-3, 4-15');
  await expect(page.locator('.waits')).toHaveText('This PDF has the pages 1 to 12.');
  await look(page, 'papers-split');
});

test('a PC without Word looks as it did', async ({ page }) => {
  await open(page, 'office=none');
  await bring(page, REPORT);
  // Something that works here comes first.
  await expect(offer(page, 'Pages')).toBeChecked();
  await offer(page, 'To Word').click();
  await expect(page.locator('.promise')).toContainText('This needs Microsoft Word');
  await look(page, 'papers-no-word');
  await page.evaluate(() => window.standIn.repair());
  await page.getByRole('button', { name: 'Look again' }).click();
  await expect(main(page)).toHaveText('Turn it into Word');
});

const MANY = Array.from({ length: 12 }, (_, i) => `chapter-${i + 1}.pdf`);
for (const size of ['small', 'large'] as const) {
  test(`many papers in the ${size} window look as they did`, async ({ page }) => {
    await page.setViewportSize(SIZES[size]);
    await open(page);
    await bring(page, 'signed-form.pdf', ...MANY, LETTER, 'locked.pdf', 'talk.mp3');
    await expect(page.locator('.left-out')).toContainText('locked.pdf');
    await expect(main(page)).toBeInViewport({ ratio: 1 });
    await look(page, `papers-many-${size}`);
  });
}

test('very large text gets one column', async ({ page }) => {
  await page.setViewportSize({ width: 500, height: 640 });
  await open(page);
  await bring(page, REPORT);
  await look(page, 'papers-one-column');
});

// ---- bringing papers in ----

test('papers open the office from every room, and photos are pages there', async ({ page }) => {
  await page.goto('/?by-hand');
  await expect(title(page)).toHaveText('Bring something in');
  await core(page).drop(REPORT);
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Documents');
  await expect(title(page)).toHaveText('What does your PDF need?');
  await core(page).drop('page-1.jpg');
  await expect(title(page)).toHaveText('What do your 2 files need?');
  await expect(row(page, 'page-1')).toContainText('Stays out of this.');
  // Only videos: whoever does that has the wrong room open.
  await core(page).drop('talk.mp4');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Convert');
});

test('papers come from the dialog or Ctrl V, and a field keeps its own paste', async ({ page }) => {
  await open(page);
  await main(page).click();
  await expect(row(page, REPORT)).toBeVisible();
  await page.keyboard.press('Control+v');
  await expect(page.getByRole('listitem')).toHaveCount(2);
  await offer(page, 'Split').click();
  await page.getByRole('textbox', { name: /Pages of each part/ }).focus();
  await page.keyboard.press('Control+v');
  // Something in the tray has the focus, and that is no field.
  await expect(page.getByRole('listitem')).toHaveCount(2);
});

test('papers without a way in say why', async ({ page }) => {
  await open(page);
  await core(page).drop(REPORT, 'locked.pdf', 'essay.doc', 'talk.mp3');
  await expect(page.locator('.left-out')).toContainText(
    'Left out: locked.pdf. This PDF needs a password.',
  );
  await expect(page.locator('.left-out')).toContainText('essay.doc, because it is in the format');
  await expect(page.locator('.left-out')).toContainText('talk.mp3, because it belongs in Convert.');
  await expect(page.getByRole('listitem')).toHaveCount(1);
});

// ---- choosing ----

test('only what fits is offered', async ({ page }) => {
  await open(page);
  const names = page.locator('.offers label');
  await bring(page, LETTER);
  await expect(names).toHaveText(['To PDF']);
  await page.getByRole('button', { name: `Remove ${LETTER}` }).click();
  await bring(page, 'page-1.jpg', 'page-2.jpg');
  await expect(names).toHaveText(['One PDF', 'Read a scan']);
  await expect(main(page)).toHaveText('Make one PDF, 2 pages');
});

test('the order is the order of the new PDF', async ({ page }) => {
  await open(page);
  await bring(page, ...THREE);
  const down = page.getByRole('button', { name: `Move ${COVER} down` });
  await down.click();
  await down.click();
  await expect(down).toBeFocused();
  await expect(down).toHaveAttribute('aria-disabled', 'true');
  await main(page).click();
  expect(await work(page)).toMatchObject([
    {
      paths: [REPORT, 'appendix.pdf', COVER].map((name) => DESK + name),
      work: { does: 'join' },
      folder: null,
    },
  ]);
});

test('what was chosen is what is asked for', async ({ page }) => {
  await open(page, 'folder=D:\\Out');
  await bring(page, REPORT);
  await offer(page, 'Split').click();
  await page.getByRole('textbox', { name: /Pages of each part/ }).fill('1-3, 4-12');
  await expect(main(page)).toHaveText('Make 2 PDFs');
  // Enter in the field starts it.
  await page.keyboard.press('Enter');
  expect(await work(page)).toMatchObject([
    {
      work: {
        does: 'split-at',
        parts: [
          [0, 2],
          [3, 11],
        ],
      },
      folder: 'D:\\Out',
    },
  ]);
  await core(page).say(REPORT, done('lab-report in parts', '2 PDFs.'));
  await main(page).click();
  // The same paper is still on the desk for the next thing.
  await offer(page, 'Pictures').click();
  await page.getByLabel('Type').selectOption('PNG');
  await page.getByLabel('Sharp enough').selectOption('for paper');
  await main(page).click();
  expect(await work(page)).toMatchObject([{ work: { does: 'pictures', to: 'png', dpi: 300 } }]);
});

test('a scan is read in the languages that were chosen', async ({ page }) => {
  await open(page);
  await bring(page, SCAN);
  await page.getByRole('checkbox', { name: 'English' }).click();
  await expect(page.locator('.waits')).toHaveText('Choose at least one language.');
  // It looks quiet, and it does nothing.
  await main(page).click({ force: true });
  expect(await core(page).asked('work')).toHaveLength(0);
  await page.getByRole('checkbox', { name: 'Bangla' }).click();
  await page.getByRole('checkbox', { name: 'English' }).click();
  await page.getByRole('switch', { name: 'Keep it a PDF' }).click();
  await main(page).click();
  expect(await work(page)).toMatchObject([
    { work: { does: 'read', languages: ['ben', 'eng'], pdf: true } },
  ]);
});

test('more languages have a folder', async ({ page }) => {
  await open(page);
  await bring(page, SCAN);
  await page.getByRole('button', { name: 'Add a language' }).click();
  expect(await core(page).asked('showLanguages')).toHaveLength(1);
});

// ---- Microsoft Office ----

test('Office is used only after a yes, and the yes is kept', async ({ page }) => {
  await open(page);
  await bring(page, REPORT);
  await main(page).click();
  await page.keyboard.press('Escape');
  await expect(title(page)).toHaveText('What does your PDF need?');
  await main(page).click();
  await page.getByRole('button', { name: 'Not now' }).click();
  expect(await core(page).asked('work')).toHaveLength(0);
  expect(await core(page).asked('save')).toHaveLength(0);
  await main(page).click();
  await page.getByRole('button', { name: 'Yes, use it' }).click();
  await expect(title(page)).toHaveText('Making a Word file');
  expect(await work(page)).toMatchObject([{ work: { does: 'to-word', microsoft: true } }]);
  expect((await core(page).asked('save')).at(-1)?.[1]).toMatchObject({ microsoft: true });
});

test('LibreOffice makes a PDF without a question', async ({ page }) => {
  await open(page, 'office=libre');
  await bring(page, LETTER);
  await main(page).click();
  await expect(title(page)).toHaveText('Making a PDF');
  expect(await work(page)).toMatchObject([{ work: { does: 'to-pdf', microsoft: false } }]);
});

// ---- the work ----

test('a scan that was meant for Word can be read instead', async ({ page }) => {
  await open(page, 'microsoft=yes');
  await bring(page, REPORT);
  await main(page).click();
  await core(page).say(REPORT, IS_SCAN);
  await expect(title(page)).toHaveText('Your file is not ready');
  await expect(row(page, REPORT)).toContainText('Your originals are safe.');
  await page.getByRole('button', { name: 'Read it' }).click();
  await expect(offer(page, 'Read a scan')).toBeChecked();
  await expect(row(page, REPORT)).toBeVisible();
});

test('Office takes a moment to stop, and the panel says so', async ({ page }) => {
  await open(page, 'microsoft=yes&slow-stop');
  await bring(page, REPORT);
  await main(page).click();
  await main(page).click();
  await expect(main(page)).toHaveText('Stopping');
  await expect(row(page, REPORT)).toContainText('Stopping');
  await main(page).click({ force: true });
  expect(await core(page).asked('cancel')).toHaveLength(1);
  await core(page).say(REPORT, { is: 'cancelled' });
  await expect(title(page)).toHaveText('Stopped');
  await expect(row(page, REPORT)).toContainText('Stopped. Your originals are safe.');
});

test('a folder that cannot be written to can be changed', async ({ page }) => {
  await open(page);
  await bring(page, REPORT);
  await offer(page, 'Shrink').click();
  await main(page).click();
  const reason = 'Quintray may not save into this folder.';
  await core(page).say(REPORT, { is: 'failed', reason, next: 'other-folder', log: '' });
  await page.getByRole('button', { name: 'Save elsewhere' }).click();
  await expect(row(page, REPORT)).toContainText('Waiting for its turn');
  expect(await work(page)).toMatchObject([{ folder: 'D:\\New files', work: { does: 'shrink' } }]);
});

test('work that cannot even start says so', async ({ page }) => {
  await open(page, 'broken');
  await bring(page, REPORT, COVER);
  await main(page).click();
  await expect(page.locator('.rows')).toContainText('Not saved. The work could not start.');
  await expect(page.getByRole('button', { name: 'Try again' })).toBeVisible();
});

test('papers and photos are worked on side by side', async ({ page }) => {
  await open(page);
  await bring(page, REPORT, COVER);
  await main(page).click();
  await page.getByRole('navigation').getByRole('button', { name: 'Convert' }).click();
  await page.evaluate(() => window.standIn.drop('IMG_1.heic'));
  await main(page).click();
  await expect(title(page)).toHaveText('Converting your file');
  await core(page).say(REPORT, done('lab-report and 1 more.pdf', '13 pages.'));
  await expect(title(page)).toHaveText('Converting your file');
  await page.getByRole('navigation').getByRole('button', { name: 'Documents' }).click();
  await expect(title(page)).toHaveText('Your PDF is ready');
  await page.getByRole('button', { name: 'Show lab-report and 1 more.pdf' }).click();
  expect(await core(page).asked('show')).toEqual([['show', `${DESK}lab-report and 1 more.pdf`]]);
  await page.getByRole('button', { name: 'Clear the desk' }).click();
  await expect(title(page)).toHaveText('Bring your papers in');
  await expect(main(page)).toBeFocused();
});

test('Ctrl K chooses for papers that are there, or asks for some', async ({ page }) => {
  await open(page);
  const say = async (words: string) => {
    await page.keyboard.press('Control+k');
    await page.keyboard.type(words);
    await page.keyboard.press('Enter');
  };
  await say('make a pdf smaller');
  await expect(offer(page, 'Shrink')).toBeChecked();
  await expect(row(page, REPORT)).toBeVisible();
  await say('split');
  await expect(offer(page, 'Split')).toBeChecked();
  expect(await core(page).asked('chooseFiles')).toHaveLength(1);
});

// ---- by keyboard, and for ears ----

test('everything works by keyboard', async ({ page }) => {
  await open(page);
  await main(page).focus();
  await page.keyboard.press('Enter');
  await expect(row(page, REPORT)).toBeVisible();
  await offer(page, 'To Word').focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await expect(offer(page, 'Shrink')).toBeChecked();
  await expect(offer(page, 'Shrink')).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Space');
  await expect(page.getByRole('switch')).toHaveAttribute('aria-checked', 'true');
  await main(page).focus();
  await page.keyboard.press('Enter');
  expect(await work(page)).toMatchObject([{ work: { does: 'shrink', smallest: true } }]);
  await expect(main(page)).toBeFocused();
});

test('each change is read aloud once', async ({ page }) => {
  await open(page);
  const heard = page.locator('.panel [role=status]');
  await bring(page, REPORT, COVER);
  await offer(page, 'Shrink').click();
  await main(page).click();
  await expect(heard).toHaveText('Making them smaller');
  await core(page).say(REPORT, { is: 'running', share: 0.5 });
  await expect(heard).toHaveText('Making them smaller');
  await core(page).say(REPORT, done('lab-report small.pdf', '2.4 MB became 1.1 MB.'));
  await expect(heard).toHaveText('lab-report small.pdf is ready.');
  await core(page).say(COVER, done('cover small.pdf', '84 KB became 40 KB.'));
  await expect(heard).toHaveText('Both files are ready');
});

test('Tab only passes by, and changes nothing', async ({ page }) => {
  await open(page);
  await bring(page, REPORT);
  await offer(page, 'Split').click();
  await page.getByRole('radio', { name: /After every/ }).focus();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Tab');
  await expect(page.getByRole('textbox', { name: /Pages of each part/ })).toBeFocused();
  await expect(main(page)).toHaveText('Make 12 PDFs');
  // A letter in the field means it, and so does a click.
  await page.keyboard.type('2');
  await expect(main(page)).toHaveText('Make 1 PDF');
  await page.getByRole('spinbutton').click();
  await expect(main(page)).toHaveText('Make 12 PDFs');
});

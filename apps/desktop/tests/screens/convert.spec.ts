import type { Page } from '@playwright/test';
import type { JobState } from '../../src/core/core';
import type { StandIn } from '../../src/core/stand-in';
import { expect, look, SIZES, test } from './look';

const THREE = ['IMG_2041.heic', 'lecture-07.mkv', 'old-camera.avi'] as const;
const [PHOTO, LECTURE, CAMERA] = THREE;
const NEW_PHOTO = 'IMG_2041.jpg';

const GOOD_PHOTO: JobState = {
  is: 'done',
  path: 'C:\\Users\\Sam\\Pictures\\IMG_2041.jpg',
  proof: 'Checked. Opens at 4032 × 3024, same as the original.',
  notes: [],
};
const GOOD_VIDEO: JobState = {
  is: 'done',
  path: 'C:\\Users\\Sam\\Pictures\\lecture-07.mp4',
  proof: 'Checked. 48 min 12 s, sound and picture match.',
  notes: [],
};
const CUT_OFF: JobState = {
  is: 'failed',
  reason: 'Only 12 s of 6 min 4 s would play.',
  next: 'other-format',
  log: 'error while decoding stream #0:0\nInvalid data found when processing input',
};
const DAMAGED: JobState = {
  is: 'failed',
  reason: 'This file is damaged or cut off.',
  next: 'other-copy',
  log: 'moov atom not found',
};

const main = (page: Page) => page.locator('.panel .main');
const title = (page: Page) => page.getByRole('heading', { level: 2 });
const row = (page: Page, name: string) => page.getByRole('listitem').filter({ hasText: name });

/** What the core would tell the page. */
const core = (page: Page) => ({
  drop: (...names: string[]) => page.evaluate((n) => window.standIn.drop(...n), names),
  over: () => page.evaluate(() => window.standIn.over()),
  leave: () => page.evaluate(() => window.standIn.leave()),
  say: (name: string, state: JobState) =>
    page.evaluate(([n, s]) => window.standIn.say(n, s), [name, state] as const),
  asked: (what: string): Promise<StandIn['calls']> =>
    page.evaluate((w) => window.standIn.calls.filter(([name]) => name === w), what),
});

async function open(page: Page, season = 'winter', more = ''): Promise<void> {
  await page.goto(`/?by-hand&season=${season}${more}`);
  await expect(title(page)).toHaveText('Bring something in');
}

async function begin(page: Page, ...names: string[]): Promise<void> {
  await core(page).drop(...names);
  await main(page).click();
  await expect(title(page)).toContainText('Converting');
}

// ---- every state, in both seasons ----

const STATES: Record<string, (page: Page) => Promise<void>> = {
  dragging: async (page) => {
    await core(page).over();
    await expect(page.locator('.app')).toHaveClass(/\bover\b/);
  },
  ready: async (page) => {
    await core(page).drop(...THREE);
    await expect(title(page)).toHaveText('3 files to convert');
  },
  converting: async (page) => {
    await begin(page, ...THREE);
    await core(page).say(PHOTO, { is: 'checking' });
    await core(page).say(LECTURE, { is: 'running', share: 0.43 });
    await expect(title(page)).toHaveText('Converting 3 files');
  },
  checking: async (page) => {
    await begin(page, ...THREE);
    await core(page).say(PHOTO, GOOD_PHOTO);
    await core(page).say(LECTURE, { is: 'checking' });
    await core(page).say(CAMERA, { is: 'queued' });
    await expect(row(page, LECTURE)).toContainText('Checking it against the original');
  },
  'more-files': async (page) => {
    await begin(page, PHOTO);
    await core(page).drop(LECTURE, 'notes.docx');
    await expect(page.getByRole('button', { name: 'Convert 1 more' })).toBeVisible();
  },
  'some-failed': async (page) => {
    await begin(page, ...THREE);
    await core(page).say(PHOTO, GOOD_PHOTO);
    await core(page).say(LECTURE, GOOD_VIDEO);
    await core(page).say(CAMERA, CUT_OFF);
    await expect(title(page)).toHaveText('2 of 3 are ready');
  },
  'all-ready': async (page) => {
    await begin(page, PHOTO, LECTURE);
    await core(page).say(PHOTO, GOOD_PHOTO);
    await core(page).say(LECTURE, GOOD_VIDEO);
    await expect(title(page)).toHaveText('Both files are ready');
  },
};

for (const season of ['winter', 'summer']) {
  for (const [name, reach] of Object.entries(STATES)) {
    test(`${name} in ${season} looks as it did`, async ({ page }) => {
      await open(page, season);
      await reach(page);
      await look(page, `convert-${name}-${season}`);
    });
  }
}

const MANY = Array.from({ length: 12 }, (_, i) => `IMG_${2041 + i}.heic`);

for (const size of ['small', 'large'] as const) {
  test(`many files in the ${size} window look as they did`, async ({ page }) => {
    await page.setViewportSize(SIZES[size]);
    await open(page);
    await core(page).drop(...MANY, LECTURE, 'notes.docx');
    await expect(title(page)).toHaveText('13 files to convert');
    await expect(main(page)).toBeInViewport({ ratio: 1 });
    await look(page, `convert-many-${size}`);
  });
}

// ---- bringing files in ----

test('files come from the dialog, a drop or Ctrl V', async ({ page }) => {
  await open(page);
  await page.getByRole('button', { name: 'Choose files' }).click();
  await expect(page.getByRole('listitem')).toHaveCount(3);
  await page.keyboard.press('Control+v');
  await expect(row(page, 'Screenshot 41.png')).toBeVisible();
  await core(page).drop('a.wav', 'b.docx', 'holiday');
  await expect(title(page)).toHaveText('5 files to convert');
  await expect(page.locator('.left-out')).toHaveText(
    'Left out: b.docx, because this room only knows photos, videos and sound. holiday, because it is a folder.',
  );
  await page.getByRole('button', { name: 'Add more files' }).click();
  await expect(page.getByRole('listitem')).toHaveCount(5);
});

for (const season of ['winter', 'summer']) {
  test(`after a crash the room says so, in ${season}`, async ({ page }) => {
    await open(page, season, '&crashed');
    const words =
      'The window stopped working and was opened again. Files that were being converted were stopped. History shows them.';
    await expect(page.locator('.left-out')).toHaveText(words);
    await expect(page.getByRole('status')).toHaveText(words);
    await look(page, `convert-crashed-${season}`);
    // The sentence has done its work when the next files come.
    await page.evaluate(() => window.standIn.drop('a.heic'));
    await expect(page.locator('.left-out')).toHaveCount(0);
  });
}

test('files dropped on another room open the workshop', async ({ page }) => {
  await open(page);
  await page.getByRole('navigation').getByRole('button', { name: 'Study' }).click();
  await expect(title(page)).toHaveText('The attic is still dark');
  await core(page).over();
  await expect(page.locator('.app')).toHaveClass(/\bover\b/);
  await core(page).drop(PHOTO);
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Convert');
  await expect(title(page)).toHaveText('1 file to convert');
  await expect(page.locator('.app')).not.toHaveClass(/\bover\b/);
});

test('the list is still there after a look into another room', async ({ page }) => {
  await open(page);
  await begin(page, ...THREE);
  await page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
  await core(page).say(PHOTO, GOOD_PHOTO);
  await page.getByRole('navigation').getByRole('button', { name: 'Convert' }).click();
  await expect(row(page, NEW_PHOTO)).toContainText('Checked.');
});

// ---- choosing ----

test('each file has its own choice, and four of a kind have one together', async ({ page }) => {
  await open(page);
  await core(page).drop('a.heic', 'b.heic', 'c.png', 'd.jpg', LECTURE);
  await page.getByLabel(`Convert ${LECTURE} to`).selectOption('WebM');
  await page.getByLabel('All 4 pictures to').selectOption('WebP');
  await page.getByLabel('Convert a.heic to').selectOption('PNG');
  await page.getByRole('switch', { name: 'Smallest file' }).click();
  await main(page).click();
  const [[, wishes]] = (await core(page).asked('convert')) as [[string, unknown[]]];
  expect(wishes).toMatchObject([
    { to: 'png', smallest: false },
    { to: 'webp', smallest: false },
    { to: 'webp', smallest: false },
    { to: 'webp', smallest: false },
    { to: 'webm', smallest: true },
  ]);
});

test('"Smallest file" is only there for videos', async ({ page }) => {
  await open(page);
  await core(page).drop(PHOTO);
  await expect(row(page, PHOTO)).toBeVisible();
  await expect(page.getByRole('switch')).toHaveCount(0);
});

// ---- the work ----

test('progress is real, and not made up when the engine gives no number', async ({ page }) => {
  await open(page);
  await begin(page, PHOTO, LECTURE);
  await core(page).say(PHOTO, { is: 'running', share: 0 });
  await core(page).say(LECTURE, { is: 'running', share: 0.25 });
  await expect(row(page, PHOTO)).toContainText('Converting to JPG');
  await expect(row(page, PHOTO).getByRole('progressbar')).toHaveCount(0);
  await expect(row(page, LECTURE)).toContainText('Converting to MP4, 25%');
  await expect(row(page, LECTURE).getByRole('progressbar')).toHaveAttribute('aria-valuenow', '25');
});

test('one file can be stopped, or all of them', async ({ page }) => {
  await open(page);
  await begin(page, ...THREE);
  await page.getByRole('button', { name: `Stop ${PHOTO}` }).click();
  await expect(row(page, PHOTO)).toContainText('Stopped. Your original is safe.');
  expect(await core(page).asked('cancel')).toHaveLength(1);
  await page.getByRole('button', { name: 'Stop all' }).click();
  await expect(title(page)).toHaveText('Stopped');
  await expect(page.locator('.panel .intro')).toHaveText(
    'Nothing was saved. Your originals are safe.',
  );
});

test('a double click on "Convert" does not stop the work again', async ({ page }) => {
  await open(page);
  await core(page).drop(...THREE);
  await main(page).dblclick();
  await expect(title(page)).toHaveText('Converting 3 files');
  expect(await core(page).asked('cancelAll')).toHaveLength(0);
});

test('a click meant for "Stop" does not clear a list that has just finished', async ({ page }) => {
  await open(page);
  await begin(page, PHOTO);
  // In one go, as when the work ends under the finger.
  await page.evaluate((good) => {
    window.standIn.say('IMG_2041.heic', good);
    return new Promise<void>((done) =>
      requestAnimationFrame(() => {
        document.querySelector<HTMLElement>('.panel .main')?.click();
        done();
      }),
    );
  }, GOOD_PHOTO);
  await expect(title(page)).toHaveText('Your file is ready');
  await main(page).click();
  await expect(title(page)).toHaveText('Bring something in');
});

test('files that come during the work can start at once', async ({ page }) => {
  await open(page);
  await begin(page, PHOTO);
  await core(page).drop(LECTURE);
  await expect(page.getByRole('button', { name: 'Stop', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Convert 1 more' }).click();
  await expect(title(page)).toHaveText('Converting 2 files');
  expect(await core(page).asked('convert')).toHaveLength(2);
});

// ---- after the work ----

test('a failure says why, what is safe and what to do next', async ({ page }) => {
  await open(page);
  await begin(page, ...THREE);
  await core(page).say(PHOTO, DAMAGED);
  await core(page).say(LECTURE, { ...CUT_OFF, next: 'again' });
  await core(page).say(CAMERA, CUT_OFF);
  await expect(title(page)).toHaveText('None of the 3 are ready');
  await expect(row(page, PHOTO)).toContainText(
    'Not saved. This file is damaged or cut off. If you have another copy, try that one. Your original is safe.',
  );
  await row(page, PHOTO).getByText('Details').click();
  await expect(page.getByText('moov atom not found')).toBeVisible();
  await row(page, CAMERA).getByRole('button', { name: 'Try MKV' }).click();
  await expect(row(page, CAMERA)).toContainText('Waiting for its turn');
  await row(page, LECTURE).getByRole('button', { name: 'Try again' }).click();
  const asked = await core(page).asked('convert');
  expect(asked.slice(1)).toMatchObject([
    ['convert', [{ to: 'mkv' }]],
    ['convert', [{ to: 'mp4' }]],
  ]);
});

test('a finished file can be shown in its folder', async ({ page }) => {
  await open(page);
  await begin(page, PHOTO);
  await core(page).say(PHOTO, GOOD_PHOTO);
  await page.getByRole('button', { name: `Show ${NEW_PHOTO}` }).click();
  expect(await core(page).asked('show')).toEqual([
    ['show', 'C:\\Users\\Sam\\Pictures\\IMG_2041.jpg'],
  ]);
});

test('when the work cannot even start, that is said too', async ({ page }) => {
  await open(page, 'winter', '&broken');
  await core(page).drop(PHOTO);
  await main(page).click();
  await expect(row(page, PHOTO)).toContainText('Not saved. The work could not start.');
  await expect(row(page, PHOTO).getByRole('button', { name: 'Try again' })).toBeVisible();
});

// ---- by keyboard, and for ears ----

test('the snow rests during the work, also when the mouse moves', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await open(page);
  await page.bringToFront();
  const air = () => page.evaluate(() => Reflect.get(window, 'quintray').air);
  await expect.poll(async () => (await air()).moving).toBe(true);
  await begin(page, LECTURE);
  await expect.poll(async () => (await air()).moving, { timeout: 10_000 }).toBe(false);
  const { frames } = await air();
  for (let i = 0; i < 10; i++) {
    await page.mouse.move(300 + 20 * i, 300);
    await page.waitForTimeout(40);
  }
  expect((await air()).frames).toBe(frames);
  // It falls again as soon as the work is over, without a touch.
  await core(page).say(LECTURE, GOOD_PHOTO);
  await expect.poll(async () => (await air()).moving).toBe(true);
});

test('everything works by keyboard and focus is never lost', async ({ page }) => {
  await open(page);
  const focused = () => page.evaluate(() => document.activeElement?.getAttribute('aria-label'));
  // Nothing has the focus yet, so Enter does the main action.
  await page.keyboard.press('Enter');
  await expect(page.getByRole('listitem')).toHaveCount(3);

  await page.getByRole('button', { name: `Remove ${PHOTO}` }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('listitem')).toHaveCount(2);
  expect(await focused()).toBe(`Remove ${LECTURE}`);
  await page.getByRole('button', { name: `Remove ${CAMERA}` }).focus();
  await page.keyboard.press('Enter');
  expect(await focused()).toBe(`Remove ${LECTURE}`);

  await main(page).focus();
  await page.keyboard.press('Enter');
  await expect(main(page)).toBeFocused();
  await page.getByRole('button', { name: `Stop ${LECTURE}` }).focus();
  await page.keyboard.press('Enter');
  await expect(row(page, LECTURE).getByRole('button', { name: 'Try again' })).toBeFocused();
  await page.keyboard.press('Enter');
  expect(await focused()).toBe(`Stop ${LECTURE}`);
});

test('Enter held down does not start and stop', async ({ page }) => {
  await open(page);
  await core(page).drop(...THREE);
  await main(page).focus();
  await page.keyboard.down('Enter');
  await page.keyboard.down('Enter');
  await page.keyboard.down('Enter');
  await page.keyboard.up('Enter');
  await expect(title(page)).toHaveText('Converting 3 files');
  expect(await core(page).asked('cancelAll')).toHaveLength(0);
});

test('Enter without focus never stops the work', async ({ page }) => {
  await open(page);
  await core(page).drop(...THREE);
  await expect(title(page)).toHaveText('3 files to convert');
  await page.keyboard.press('Enter');
  await expect(title(page)).toHaveText('Converting 3 files');
  await page.keyboard.press('Enter');
  await expect(title(page)).toHaveText('Converting 3 files');
  expect(await core(page).asked('cancelAll')).toHaveLength(0);
});

test('each change is read aloud once', async ({ page }) => {
  await open(page);
  const heard = page.locator('.panel [role=status]');
  await begin(page, PHOTO, LECTURE);
  await expect(heard).toHaveText('Converting 2 files');
  await core(page).say(LECTURE, { is: 'running', share: 0.5 });
  await expect(heard).toHaveText('Converting 2 files');
  await core(page).say(PHOTO, GOOD_PHOTO);
  await expect(heard).toHaveText(`${PHOTO} is ready.`);
  await core(page).say(LECTURE, GOOD_VIDEO);
  await expect(heard).toHaveText('Both files are ready');
});

// ---- names from anywhere ----

test('long names keep their end, and odd names are only text', async ({ page }) => {
  await open(page);
  const long = `${'Lecture on operating systems '.repeat(4)}part 2.mkv`;
  const bangla = 'বাংলাদেশের মুক্তিযুদ্ধের ইতিহাস এবং আমাদের পরিবারের পুরনো ছবি.png';
  const nasty = '<img src=x onerror=alert(1)> & %20.jpg';
  await core(page).drop(long, bangla, nasty);
  await expect(row(page, long)).toBeVisible();
  await expect(row(page, nasty)).toBeVisible();
  await expect(page.locator('.rows img')).toHaveCount(0);
  expect(await shown(page, long, 'part 2')).toBe(true);
  await look(page, 'convert-names');
});

/** Whether these letters of a file name can be seen, and not only a part of them. */
const shown = (page: Page, name: string, letters: string) =>
  row(page, name)
    .locator('strong')
    .evaluate((strong, wanted) => {
      const walk = document.createTreeWalker(strong, NodeFilter.SHOW_TEXT);
      while (walk.nextNode()) {
        const text = walk.currentNode as Text;
        const box = text.parentElement as HTMLElement;
        const at = text.data.indexOf(wanted);
        if (at < 0 || box.classList.contains('for-ears')) continue;
        const range = document.createRange();
        range.setStart(text, at);
        range.setEnd(text, at + wanted.length);
        const right = Math.min(
          box.getBoundingClientRect().right,
          strong.getBoundingClientRect().right,
        );
        // The three dots stand in the last part of a box whose text does not fit, even by a hair.
        const all = document.createRange();
        all.selectNodeContents(box);
        const over = all.getBoundingClientRect().width - box.getBoundingClientRect().width;
        const dots = over > 0.01 ? 14 : 0;
        return range.getBoundingClientRect().right <= right - dots + 0.5;
      }
      return false;
    }, letters);

test('photos from a phone can be told apart in the smallest window', async ({ page }) => {
  await open(page);
  await core(page).drop('IMG_2041.heic', 'IMG_2042.heic', '20261229_193042.jpg');
  await expect(title(page)).toHaveText('3 files to convert');
  for (const width of [960, 1000]) {
    await page.setViewportSize({ width, height: 640 });
    expect(await shown(page, 'IMG_2041.heic', 'IMG_2041'), `at ${width}`).toBe(true);
    expect(await shown(page, 'IMG_2042.heic', 'IMG_2042'), `at ${width}`).toBe(true);
    expect(await shown(page, '20261229_193042.jpg', '193042'), `at ${width}`).toBe(true);
  }
});

// How fast it is is measured on a release build, in tests/measure. This counts instead.
test('with five hundred files, news about one of them draws only that one again', async ({
  page,
}) => {
  await open(page);
  await begin(page, ...Array.from({ length: 500 }, (_, i) => `${i}.jpg`));
  await expect(page.getByRole('listitem')).toHaveCount(500);
  const drawn = () => page.evaluate(() => Reflect.get(window, 'quintray').rows as number);
  const before = await drawn();
  await core(page).say('250.jpg', { is: 'running', share: 0.5 });
  await expect(row(page, '250.jpg')).toContainText('50%');
  // React draws twice in development, to find mistakes.
  expect((await drawn()) - before).toBe(2);
});

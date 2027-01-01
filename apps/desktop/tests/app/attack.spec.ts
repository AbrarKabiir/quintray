import { type ChildProcess, spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { type Desk, ENDED, press, row, test, title } from './desk';
import { ENGINES, expect, PROGRAM, Quintray } from './quintray';
import { dismissDialogs, drop, readMessage } from './windows';

test.use({ settings: { welcomed: true, indexOnBattery: true } });

/** A job that takes longer than any of these tests. */
async function startLongJob(app: Quintray, desk: Desk): Promise<void> {
  drop(app, desk.video('long.mp4', 300));
  await app.page.getByRole('combobox', { name: 'Convert long.mp4 to' }).selectOption('webm');
  await press(app, 'Convert it');
  await expect(row(app, 'long.mp4')).toContainText(/, [1-9]\d?%/, { timeout: 20_000 });
}

test('names that look like something else are shown as they are', async ({ desk, app }) => {
  const names = [
    '&lt;img src=x onerror=alert(1)&gt;.jpg',
    "'); alert(1); ('.jpg",
    '{{7+7}} %3Cb%3E.jpg',
    'photo\u202egpj.jpg',
    `${'very long '.repeat(22)}.jpg`,
    'ছবি 🏖️ 写真.jpg',
  ];
  drop(app, ...names.map((name) => desk.copy('photo.jpg', name)));
  await expect(app.page.locator('.rows li')).toHaveCount(names.length);
  await app.page.screenshot({ path: 'test-results/real/odd-names.png' });
  const shown = await app.page.locator('.rows li').evaluateAll((rows) =>
    rows.map((one) => ({
      text: one.textContent,
      wide: one.scrollWidth > one.clientWidth + 1,
      elements: one.querySelectorAll('img[src="x"], b').length,
    })),
  );
  names.forEach((name, i) => {
    expect(shown[i]?.text?.replace(/\u2026/g, ''), name).toContain(name.slice(0, 8));
    expect(shown[i], name).toMatchObject({ wide: false, elements: 0 });
  });
  await press(app, 'Convert all 6');
  const made = names.map((name) => name.replace(/jpg$/, 'webp').replace(/\s+\.webp$/, ' .webp'));
  await expect.poll(() => desk.made().length, { timeout: ENDED }).toBe(made.length);
  await expect(app.page.locator('.rows li').filter({ hasText: 'Checked' })).toHaveCount(6);
});

/** Twenty seconds of clicks and keys. Says how many. */
function pressEverything(app: Quintray): Promise<number> {
  // The same "random" order each time. What opens Explorer or another program, forgets something,
  // starts Word or changes the clipboard is left out.
  return app.page.evaluate(async () => {
    let seed = 20261230;
    const dice = (sides: number) => {
      seed = (seed * 1103515245 + 12345) % 2147483648;
      return seed % sides;
    };
    const notThese =
      /choose|show|folder|licen|somewhere|forget|clear history|microsoft|yes, use|copy|^open |open the file|^add a /i;
    let count = 0;
    const until = performance.now() + 20_000;
    while (performance.now() < until) {
      const all = [...document.querySelectorAll<HTMLElement>('button, select, input')].filter(
        (one) => {
          const name = `${one.textContent} ${one.getAttribute('aria-label')} ${one.title}`;
          return one.checkVisibility() && !one.matches(':disabled') && !notThese.test(name);
        },
      );
      const one = all[dice(all.length)];
      if (one instanceof HTMLSelectElement) {
        one.selectedIndex = dice(one.options.length);
        one.dispatchEvent(new Event('change', { bubbles: true }));
      } else one?.click();
      const key = ['Escape', 'ArrowDown', 'Tab', 'k'][dice(12)];
      if (key) {
        const press = { key, ctrlKey: key === 'k', bubbles: true, cancelable: true };
        (document.activeElement ?? document.body).dispatchEvent(
          new KeyboardEvent('keydown', press),
        );
      }
      count += 1;
      await new Promise((later) => setTimeout(later, dice(5) === 0 ? 120 : 8));
    }
    return count;
  });
}

test('somebody who presses everything at once breaks nothing', async ({ desk, app }) => {
  const { page } = app;
  const wrong: string[] = [];
  page.on('pageerror', (error) => wrong.push(error.message));
  page.on('console', (said) => said.type() === 'error' && wrong.push(said.text()));
  const files = Array.from({ length: 40 }, (_, i) => desk.copy('photo.jpg', `photo ${i}.jpg`));
  files.push(desk.copy('clip.mp4'), desk.copy('tone.mp3'), desk.write('notes.txt', 'no picture'));
  files.push(desk.cut('photo.png', 'half.png'), desk.old('old.avi', 10));
  drop(app, ...files);
  await expect(page.locator('.rows li').first()).toBeVisible();

  const pressed = await pressEverything(app);
  expect(pressed).toBeGreaterThan(300);
  expect(wrong).toEqual([]);
  // "Pictures to JPG" asks for files when there are none. It may ask only once at a time.
  expect(dismissDialogs(app)).toBeLessThanOrEqual(1);

  // It still works: whatever is running can be stopped, and new files can be converted.
  await page.keyboard.press('Escape');
  await page.evaluate(() => Reflect.get(window, '__TAURI_INTERNALS__').invoke('cancel_all'));
  await expect
    .poll(() => desk.made().filter((name) => name.endsWith('.partial')), { timeout: 10_000 })
    .toEqual([]);
  drop(app, desk.copy('photo.jpg', 'the last one.jpg'));
  await page.waitForTimeout(1500);
  await page.screenshot({ path: 'test-results/real/after-the-monkey.png' });
  await expect(row(app, 'the last one.jpg')).toBeVisible();
});

test('somebody who presses everything in Documents breaks nothing', async ({ desk, app }) => {
  const { page } = app;
  const wrong: string[] = [];
  page.on('pageerror', (error) => wrong.push(error.message));
  page.on('console', (said) => said.type() === 'error' && wrong.push(said.text()));
  await press(app, 'Documents');
  const files = [
    'notes.pdf',
    'turned.pdf',
    'bangla.pdf',
    'signed.pdf',
    'locked.pdf',
    'guarded.pdf',
  ];
  drop(app, ...files.map((name) => desk.copy(name)), desk.cut('notes.pdf', 'half.pdf'));
  await expect(page.locator('.panel .main')).toBeVisible();
  expect(await pressEverything(app)).toBeGreaterThan(300);
  expect(wrong).toEqual([]);
  expect(dismissDialogs(app)).toBeLessThanOrEqual(1);

  await page.keyboard.press('Escape');
  await page.evaluate(() => Reflect.get(window, '__TAURI_INTERNALS__').invoke('cancel_all'));
  await expect
    .poll(() => desk.made().filter((name) => name.endsWith('.partial')), { timeout: 10_000 })
    .toEqual([]);
  await page.screenshot({ path: 'test-results/real/after-the-monkey-in-documents.png' });
  drop(app, desk.copy('notes.pdf', 'the last one.pdf'));
  await expect(page.locator('.panel')).toContainText('the last one', { timeout: 10_000 });
});

for (const what of ['files', 'an assignment'] as const) {
  test(`somebody who presses everything with ${what} in Share breaks nothing`, async ({
    desk,
    app,
  }) => {
    const { page } = app;
    const wrong: string[] = [];
    page.on('pageerror', (error) => wrong.push(error.message));
    page.on('console', (said) => said.type() === 'error' && wrong.push(said.text()));
    const work = desk.project('Lab 3', {
      'src/main.py': 'print(1)',
      'src/.env': 'A=1',
      'node_modules/a.js': '1',
      'readme.md': '# Lab',
    });
    const files = ['photo.jpg', 'photo.heic', 'clip.mp4', 'phone.mov', 'notes.pdf', 'locked.pdf'];
    await press(app, 'Share');
    if (what === 'files') {
      drop(app, ...files.map((name) => desk.copy(name)), desk.cut('photo.png', 'half.png'));
    } else drop(app, work);
    await expect(page.locator('.panel .main')).toBeVisible();
    expect(await pressEverything(app)).toBeGreaterThan(300);
    expect(wrong).toEqual([]);
    expect(dismissDialogs(app)).toBeLessThanOrEqual(1);

    await page.keyboard.press('Escape');
    await page.evaluate(() => Reflect.get(window, '__TAURI_INTERNALS__').invoke('cancel_all'));
    await expect
      .poll(() => desk.made().filter((name) => name.endsWith('.partial')), { timeout: 10_000 })
      .toEqual([]);
    const name = what.replace(' ', '-');
    await page.screenshot({ path: `test-results/real/after-the-monkey-with-${name}.png` });
    drop(app, desk.copy('photo.jpg', 'the last one.jpg'));
    await expect(page.locator('.panel, .rows').first()).toContainText('the last one', {
      timeout: 10_000,
    });
  });
}

test('somebody who presses everything in Find breaks nothing', async ({ desk, app }) => {
  const { page } = app;
  const wrong: string[] = [];
  page.on('pageerror', (error) => wrong.push(error.message));
  page.on('console', (said) => said.type() === 'error' && wrong.push(said.text()));
  const folder = desk.project('Notes', {
    'week 1.md': '# Deadlock\n\nFour conditions.\n',
    'week 2.md': 'How to avoid a deadlock.\n',
    'code/main.c': 'int main(void) { return 0; } // deadlock\n',
  });
  for (const name of ['notes.pdf', 'letter.docx', 'slides.pptx', 'locked.pdf', 'page-photo.jpg']) {
    desk.copy(name, `Notes/${name}`);
  }
  await press(app, 'Find');
  drop(app, folder);
  const field = page.getByLabel('Search your files');
  await field.fill('the');
  await expect(row(app, 'notes.pdf')).toBeVisible({ timeout: 20_000 });
  expect(await pressEverything(app)).toBeGreaterThan(300);
  expect(wrong).toEqual([]);
  expect(dismissDialogs(app)).toBeLessThanOrEqual(1);
  await page.keyboard.press('Escape');
  await page.screenshot({ path: 'test-results/real/after-the-monkey-in-find.png' });

  await page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
  if (await page.getByRole('button', { name: 'Back', exact: true }).isVisible()) {
    await press(app, 'Back');
  }
  if (await page.getByRole('button', { name: 'Back to searching' }).isVisible()) {
    await press(app, 'Back to searching');
  }
  // It may have been taken out.
  drop(app, folder);
  await field.fill('deadlock');
  await expect(row(app, 'week 2.md')).toBeVisible({ timeout: 20_000 });
});

test('words that look like orders are only shown', async ({ desk, app }) => {
  const { page } = app;
  const folder = desk.project('Notes', {
    'page.html': 'anchor <img src=x onerror="document.title=1"> <b>bold</b> &amp; {{7*7}}\n',
    "'; DROP TABLE files; --.txt": 'anchor "NEAR" (OR) * ^ -- \n',
    'turned.txt': 'anchor \u202egnp.exe\u202c end\n',
    'long.txt': `anchor${'x'.repeat(30_000)} anchor\n`,
  });
  await press(app, 'Find');
  drop(app, folder);
  const field = page.getByLabel('Search your files');
  await field.fill('anchor');
  await expect(page.locator('.hits li')).toHaveCount(4, { timeout: 20_000 });
  const shown = await page.locator('.hits').evaluate((list) => ({
    text: list.textContent ?? '',
    foreign: list.querySelectorAll('img, b').length,
    // The button around a sentence is a little wider, so that a finger meets it.
    wide: [...list.querySelectorAll('span, mark, b, small')].some(
      (one) => one.getBoundingClientRect().right > list.getBoundingClientRect().right + 1,
    ),
  }));
  expect(shown).toMatchObject({ foreign: 0, wide: false });
  expect(shown.text).toContain('<b>bold</b> &amp; {{7*7}}');
  expect(shown.text).not.toContain('\u202e');
  await page.screenshot({ path: 'test-results/real/odd-words.png' });
  for (const asked of ['" OR 1=1', 'text:anchor*', '^(', '\u202e', 'NEAR(', 'x'.repeat(5000)]) {
    await field.fill(asked);
    await page.waitForTimeout(150);
    await expect(page.locator('.panel .problem')).toHaveCount(0);
  }
  await field.fill('DROP TABLE');
  await expect(page.locator('.hits li')).toHaveCount(1);
});

test('nonsense for the search is refused, and it shows no file of others', async ({
  desk,
  app,
}) => {
  desk.write('secret.txt', 'anchor');
  const folder = desk.project('Notes', { 'a.txt': 'anchor' });
  await press(app, 'Find');
  drop(app, folder);
  await app.page.getByLabel('Search your files').fill('anchor');
  await expect(row(app, 'a.txt')).toBeVisible({ timeout: 20_000 });
  const answers = await app.page.evaluate(
    async ([secret, around]) => {
      const { invoke } = Reflect.get(window, '__TAURI_INTERNALS__');
      const badly: [string, object][] = [
        ['search', {}],
        ['search', { asked: 5, most: 1 }],
        ['search', { asked: 'a', most: -1 }],
        ['add_folders', { paths: 'C:' }],
        ['remove_folder', { id: 'all' }],
        ['see_found', { path: secret }],
      ];
      const refused: string[] = [];
      for (const [name, what] of badly) await invoke(name, what).catch(() => refused.push(name));
      const whole = JSON.stringify('whole');
      const line = JSON.stringify({ line: 1 });
      const none = [];
      for (const path of [secret, around, 'C:\\Windows\\win.ini', '', 'Z:\\none']) {
        for (const spot of [whole, line, '{', 'null', '{"page":0}', '{"page":4294967295}']) {
          none.push(await invoke('see_found', { path, spot, asked: 'anchor' }));
          none.push(await invoke('picture_of_found', { path, spot, asked: 'anchor' }));
        }
        none.push((await invoke('open_found', { path })) === 'gone' ? null : path);
      }
      await invoke('remove_folder', { id: 987654 });
      const { refused: notAdded } = await invoke('add_folders', {
        paths: ['', 'Z:\\none', 'a\0b'],
      });
      return { refused, badly: badly.map(([name]) => name), none, notAdded: notAdded.length };
    },
    [desk.path('secret.txt'), `${folder}\\..\\secret.txt`],
  );
  expect(answers.refused).toEqual(answers.badly);
  expect(answers.none.filter((one) => one !== null)).toEqual([]);
  expect(answers.notAdded).toBe(3);
  await expect(row(app, 'a.txt')).toBeVisible();
});

test('an index that is damaged or full of nonsense is made again', async ({ desk }) => {
  const folder = desk.project('Notes', { 'a.txt': 'anchor' });
  const settings = { welcomed: true, indexOnBattery: true };
  let app = await Quintray.open({ settings });
  const { data } = app;
  const isFound = async () => {
    await app.pretendFocus(true);
    await press(app, 'Find');
    if (!(await app.page.getByLabel('Search your files').isVisible())) drop(app, folder);
    await app.page.getByLabel('Search your files').fill('anchor');
    await expect(row(app, 'a.txt')).toBeVisible({ timeout: 20_000 });
  };
  await isFound();
  await app.crash();
  await app.close({ keepData: true });
  writeFileSync(path.join(data, 'search.db'), 'nonsense '.repeat(5000));
  app = await Quintray.open({ data });
  await isFound();
  await app.close();
});

test('a double click opens one dialog, not two', async ({ app }) => {
  await app.page.getByRole('button', { name: 'Choose files' }).dblclick();
  await app.page.waitForTimeout(1500);
  expect(dismissDialogs(app)).toBe(1);
  // It can be opened again after that.
  await press(app, 'Choose files');
  await app.page.waitForTimeout(1500);
  expect(dismissDialogs(app)).toBe(1);
});

test('nonsense from the page is refused, and the window lives', async ({ app }) => {
  const answers = await app.page.evaluate(async () => {
    const invoke = Reflect.get(window, '__TAURI_INTERNALS__').invoke;
    const orders: [string, object][] = [
      ['convert', {}],
      ['convert', { wishes: 'all' }],
      ['convert', { wishes: [{ job: -1, path: 5, to: 'exe' }] }],
      ['cancel', { job: 'x' }],
      ['save', { settings: { season: 'spring', folder: 7 } }],
      ['look', { paths: [null] }],
      ['plugin:dialog|open', { options: {} }],
      ['plugin:opener|open_path', { path: 'C:\\Windows\\System32\\calc.exe' }],
      ['plugin:event|emit', { event: 'x' }],
      ['plugin:window|set_title', { value: 'x' }],
      ['no-such-command', {}],
    ];
    const refused: string[] = [];
    for (const [name, what] of orders) {
      await invoke(name, what).catch(() => refused.push(name));
    }
    // These are well formed. There is just nothing there.
    await invoke('cancel', { job: 987654 });
    const found = await invoke('look', { paths: ['', '\\\\?\\', 'Z:\\none', '..', 'a\0b'] });
    return { refused: refused.length, orders: orders.length, found };
  });
  expect(answers.refused).toBe(answers.orders);
  expect(answers.found).toBeInstanceOf(Array);
  await expect(app.page.getByRole('button', { name: 'Choose files' })).toBeVisible();
});

test('nonsense for documents ends as a clear message, and makes no file', async ({ desk, app }) => {
  const [notes, scan] = [desk.copy('notes.pdf'), desk.copy('scan.pdf')];
  const answers = await app.page.evaluate(
    async ([notes, scan]) => {
      const { invoke } = Reflect.get(window, '__TAURI_INTERNALS__');
      const refused: string[] = [];
      const badly: [string, object][] = [
        ['work', {}],
        ['work', { wishes: [{ job: 1, paths: [notes], work: { does: 'burn' }, folder: null }] }],
        ['work', { wishes: [{ job: 1, paths: notes, work: { does: 'join' }, folder: null }] }],
        [
          'work',
          { wishes: [{ job: 1, paths: [notes], work: { does: 'split-every', pages: -1 } }] },
        ],
        ['glance', { path: 7 }],
        ['draw_pages', { path: notes, first: -1, count: 1, dpi: 20 }],
        ['copy_text', { text: null }],
      ];
      for (const [name, what] of badly) await invoke(name, what).catch(() => refused.push(name));

      // These are well formed, and ask for what cannot be.
      const work = [
        [[], { does: 'join' }],
        [[notes], { does: 'arrange', leaves: [] }],
        [[notes], { does: 'arrange', leaves: [{ page: 4_000_000_000, turn: 0 }] }],
        [[notes], { does: 'arrange', leaves: [{ page: 0, turn: 45 }] }],
        [[notes], { does: 'split-at', parts: [[2, 0]] }],
        [[notes], { does: 'split-at', parts: [] }],
        [[notes], { does: 'pictures', to: 'mp4', dpi: 150 }],
        [[scan], { does: 'read', languages: [], pdf: false }],
        [[scan], { does: 'read', languages: ['..\\\\..\\\\eng'], pdf: false }],
        [[scan], { does: 'read', languages: ['eng+ben', '-l', 'xyz'], pdf: true }],
        [[scan], { does: 'to-word', microsoft: false }],
        [['Z:\\none.pdf'], { does: 'shrink', smallest: true }],
        [['a\0b.pdf', '..', ''], { does: 'album' }],
      ].map(([paths, work], i) => ({ job: 5000 + i, paths, work, folder: null }));
      await invoke('work', { wishes: work });
      const seen = await invoke('glance', { path: 'Z:\\none.pdf' });
      const drawn = await invoke('draw_pages', { path: notes, first: 900, count: 5, dpi: 20 });
      return { refused, badly: badly.map(([name]) => name), seen, drawn };
    },
    [notes, scan],
  );
  expect(answers.refused).toEqual(answers.badly);
  expect(answers.seen).toMatchObject({ is: 'refused' });
  expect(answers.drawn).toEqual([]);
  await app.page.waitForTimeout(4000);
  expect(desk.made()).toEqual([]);

  // A number that is too small or too large becomes the nearest one that makes sense.
  await app.page.evaluate(async (notes) => {
    const { invoke } = Reflect.get(window, '__TAURI_INTERNALS__');
    const wishes = [
      { does: 'join' },
      { does: 'split-every', pages: 0 },
      { does: 'pictures', to: 'png', dpi: 0 },
      { does: 'pictures', to: 'jpg', dpi: 4_000_000_000 },
    ].map((work, i) => ({ job: 6000 + i, paths: [notes], work, folder: null }));
    await invoke('work', { wishes });
  }, notes);
  const whole = [
    'notes as pictures',
    'notes as pictures (2)',
    'notes edited.pdf',
    'notes in parts',
  ];
  await expect.poll(() => desk.made().toSorted(), { timeout: 30_000 }).toEqual(whole);

  // And after all of that it still works.
  drop(app, notes);
  await expect(app.page.locator('.panel .main')).toHaveText('Turn it into Word');
});

test('nonsense for sending ends as a clear message, and writes only beside the files', async ({
  desk,
  app,
}) => {
  const photo = desk.copy('photo.jpg');
  const tone = desk.copy('tone.mp3');
  const work = desk.project('Lab 3', { 'main.py': 'print(1)', '.env': 'A=1' });
  const answers = await app.page.evaluate(
    async ([photo, tone, work]) => {
      const { invoke } = Reflect.get(window, '__TAURI_INTERNALS__');
      const refused: string[] = [];
      const limit = (bytes: unknown, width: unknown = null) => ({ name: 'x', bytes, width });
      const small = (one: unknown) => ({
        does: 'fit',
        limit: one,
        clean: false,
        orSmallest: false,
      });
      const pack = (name: unknown, putBack: unknown = []) => ({
        does: 'pack',
        name,
        putBack,
        most: null,
      });
      const wish = (path: unknown, work: object, i: number) => ({
        job: 7000 + i,
        paths: [path],
        work,
        folder: null,
      });
      const badly: [string, object][] = [
        ['work', { wishes: [wish(photo, small(limit(-1)), 1)] }],
        ['work', { wishes: [wish(photo, small(limit('64 MB')), 1)] }],
        ['work', { wishes: [wish(work, pack(7), 1)] }],
        ['pack_list', { root: null }],
        ['pack_name', { pattern: 7 }],
        ['save_limits', { all: 'none' }],
        ['save_limits', { all: [{ name: 7 }] }],
        ['folders', { paths: [null] }],
      ];
      for (const [name, what] of badly) await invoke(name, what).catch(() => refused.push(name));

      // These are well formed, and ask for what cannot be.
      const wishes = [
        wish(photo, small(limit(0)), 0),
        wish(photo, small(limit(1)), 1),
        wish(tone, small(limit(1000)), 2),
        wish(work, small(limit(1000)), 3),
        wish('Z:\\none.jpg', small(limit(1000)), 4),
        wish('a\0b.jpg', small(limit(1000)), 5),
        wish(photo, pack('photo'), 6),
        wish('Z:\\none', pack('none'), 7),
        wish('', pack('nothing'), 8),
        wish(work, pack(''), 9),
        wish(work, pack('CON'), 10),
      ];
      await invoke('work', { wishes });
      const seen = [];
      for (const root of ['', 'Z:\\none', 'a\0b', photo]) {
        seen.push(await invoke('pack_list', { root, putBack: ['..', 'C:\\'] }));
      }
      return { refused, badly: badly.map(([name]) => name), seen };
    },
    [photo, tone, work],
  );
  expect(answers.refused).toEqual(answers.badly);
  for (const seen of answers.seen) expect(seen).toMatchObject({ is: 'refused' });
  await app.page.waitForTimeout(4000);
  expect(desk.made()).toEqual([]);

  // A name is never a way into another folder.
  await app.page.evaluate(async (work) => {
    const { invoke } = Reflect.get(window, '__TAURI_INTERNALS__');
    const names = ['..\\..\\evil', 'C:\\evil', '{id}'];
    const wishes = names.map((name, i) => ({
      job: 8000 + i,
      paths: [work],
      work: { does: 'pack', name, putBack: ['..\\photo.jpg', 'C:\\Windows\\win.ini'], most: null },
      folder: null,
    }));
    await invoke('work', { wishes });
  }, work);
  await expect
    .poll(() => desk.made().toSorted(), { timeout: 30_000 })
    .toEqual(['..-..-evil.zip', 'C--evil.zip', 'id.zip']);

  // And after all of that it still works.
  await press(app, 'Share');
  drop(app, photo);
  await expect(app.page.locator('.panel .main')).toBeVisible();
});

test('when the page crashes it comes back and says what happened', async ({ desk, app }) => {
  await startLongJob(app, desk);
  app.killEngine('page');
  const page = await app.pageAfterCrash();
  await expect(page.locator('.left-out')).toContainText('The window stopped working');
  // The house is drawn again as well, and not only the words.
  await expect(page.locator('.house canvas')).toBeVisible();
  const frames = () => page.evaluate(() => Reflect.get(window, 'quintray').house.frames);
  await expect.poll(frames).toBeGreaterThan(5);
  await page.waitForTimeout(1500);
  await page.screenshot({ path: 'test-results/real/after-page-crash.png' });
  await expect.poll(() => desk.made(), { timeout: 10_000 }).toEqual([]);
  await page.getByRole('button', { name: 'History' }).click();
  await expect(page.locator('.rows li').filter({ hasText: 'long.mp4' })).toContainText('Stopped');
});

test('when the graphics process crashes the work goes on', async ({ desk, app }) => {
  await startLongJob(app, desk);
  app.killEngine('graphics');
  await new Promise((later) => setTimeout(later, 3000));
  await expect(row(app, 'long.mp4')).toContainText('Converting to WebM');
  await press(app, 'Settings');
  await press(app, /^Back/);
  await app.page.screenshot({ path: 'test-results/real/after-graphics-crash.png' });
  expect(desk.made()).toEqual(['long.webm.partial']);
});

test('when the whole engine of the window is gone it says so and ends', async ({ desk, app }) => {
  await startLongJob(app, desk);
  app.killEngine('all');
  const { title, text } = readMessage(app.id);
  expect(title).toBe('Quintray');
  expect(text).toContain('WebView2');
  await app.ended();
  expect(desk.made()).toEqual([]);
});

const start = (env: NodeJS.ProcessEnv): { program: ChildProcess; data: string } => {
  const data = mkdtempSync(path.join(tmpdir(), 'quintray-test-'));
  const program = spawn(PROGRAM, [], {
    stdio: 'ignore',
    env: { ...process.env, QUINTRAY_ENGINES: ENGINES, QUINTRAY_DATA_DIR: data, ...env },
  });
  return { program, data };
};

test('without WebView2 it says what is missing', async () => {
  const { program } = start({ WEBVIEW2_BROWSER_EXECUTABLE_FOLDER: 'C:\\there-is-nothing' });
  const ended = once(program, 'exit');
  const { title, text } = readMessage(program.pid ?? 0);
  expect(title).toBe('Quintray');
  expect(text).toContain('WebView2');
  expect(text).not.toMatch(/HRESULT|0x|Error\(/);
  expect((await ended)[0]).toBe(1);
});

test('it opens whatever is wrong with its own files', async () => {
  const data = mkdtempSync(path.join(tmpdir(), 'quintray-test-'));
  writeFileSync(path.join(data, 'settings.json'), '\0\0\0{"season":');
  writeFileSync(path.join(data, 'history.db'), 'this is no database'.repeat(400));
  writeFileSync(path.join(data, 'sessions'), 'this should be a folder');
  mkdirSync(path.join(data, 'settings.json.new'));
  const app = await Quintray.open({ data });
  await app.page.getByRole('button', { name: 'Summer' }).click();
  await expect(app.page.getByRole('button', { name: 'Summer' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await app.close();
});

test('somebody who presses everything in Study breaks nothing', async ({ desk, app }) => {
  const { page } = app;
  const wrong: string[] = [];
  page.on('pageerror', (error) => wrong.push(error.message));
  page.on('console', (said) => said.type() === 'error' && wrong.push(said.text()));
  await press(app, 'Study');
  const lines = Array.from({ length: 60 }, (_, i) => `question ${i}\tanswer ${i}\n`);
  drop(app, desk.write('cards.txt', lines.join('')));
  await expect(page.locator('.panel')).toContainText('60 cards added');
  expect(await pressEverything(app)).toBeGreaterThan(300);
  expect(wrong).toEqual([]);
  expect(dismissDialogs(app)).toBeLessThanOrEqual(1);
  await page.keyboard.press('Escape');
  await page.screenshot({ path: 'test-results/real/after-the-monkey-in-study.png' });

  // A card can still be written and is there.
  await page.getByRole('navigation').getByRole('button', { name: 'Study' }).click();
  const back = page.getByRole('button', { name: /^(Back|Enough)$/ });
  if (await back.first().isVisible()) await back.first().click();
  await page.getByRole('radio', { name: 'Cards', exact: true }).click();
  await page.locator('.panel .main').click();
  await page.getByLabel('Question').fill('is it alive?');
  await page.getByRole('textbox', { name: 'Answer', exact: true }).fill('yes');
  await press(app, 'Keep this card');
  await page.getByLabel('Search your cards').fill('alive');
  await expect(row(app, 'is it alive?')).toBeVisible();
});

test('cards and calendars with orders in them are only shown', async ({ desk, app }) => {
  const { page } = app;
  const evil = '<img src=x onerror="document.title=1"> <b>bold</b> &amp; {{7*7}}';
  await press(app, 'Study');
  drop(app, desk.write('cards.txt', `${evil}\t'); DROP TABLE cards; --\n`));
  await expect(page.locator('.panel')).toContainText('1 card added');
  await expect(page.locator('.rows.cards b')).toHaveText(evil);
  const tomorrow = new Date(Date.now() + 86_400_000).toISOString().slice(0, 10).replaceAll('-', '');
  drop(
    app,
    desk.write(
      'evil.ics',
      `BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:1\nSUMMARY:${evil}\nLOCATION:https://example.com/x\nDTSTART;VALUE=DATE:${tomorrow}\nEND:VEVENT\nEND:VCALENDAR\n`,
    ),
  );
  await expect(page.locator('.rows.deadlines b')).toHaveText(evil);
  // Nothing in it has become a picture or a link.
  await expect(page.locator('.panel :is(img, a, iframe)')).toHaveCount(0);
  expect(await page.title()).not.toBe('1');
  await page.getByRole('radio', { name: 'Today', exact: true }).click();
  await expect(page.locator('.question')).toHaveText(evil);
});

test('files that are no cards and no calendar change nothing', async ({ desk, app }) => {
  const { page } = app;
  await press(app, 'Study');
  for (const name of ['empty.ics', 'photo.ics', 'prose.txt']) {
    const text = {
      'empty.ics': '',
      'photo.ics': '\u0089PNG\r\n\u0000\u0001',
      'prose.txt': 'Dear all,\n',
    };
    drop(app, desk.write(name, text[name as keyof typeof text]));
    await expect(page.getByRole('alert')).toContainText(/There are no/);
    await page.getByRole('radio', { name: 'Practise', exact: true }).click();
    await expect(page.getByRole('alert')).toHaveCount(0);
    await page.getByRole('radio', { name: 'Today', exact: true }).click();
  }
  await expect(title(app)).toHaveText('No cards yet');
});

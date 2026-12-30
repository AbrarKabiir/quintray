import { type ChildProcess, spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { type Desk, ENDED, press, row, test } from './desk';
import { ENGINES, expect, PROGRAM, Quintray } from './quintray';
import { dismissDialogs, drop, readMessage } from './windows';

test.use({ settings: { welcomed: true } });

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

  // The same "random" order each time. What opens Explorer or forgets something is left out.
  const pressed = await page.evaluate(async () => {
    let seed = 20261230;
    const dice = (sides: number) => {
      seed = (seed * 1103515245 + 12345) % 2147483648;
      return seed % sides;
    };
    const notThese = /choose|show|folder|licen|somewhere|forget|clear history/i;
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

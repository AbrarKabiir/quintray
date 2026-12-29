import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { ENDED, FIXTURES, press, row, test, title } from './desk';
import { expect, Quintray } from './quintray';
import { answerFiles, answerFolder, drop, markedInExplorer, whileCopied } from './windows';

test.use({ settings: { welcomed: true } });

test('files are dropped, converted, checked and shown in their folder', async ({ desk, app }) => {
  const { page } = app;
  mkdirSync(desk.path('Trip'));
  copyFileSync(path.join(FIXTURES, 'photo.png'), desk.path('Trip/inside.png'));
  drop(
    app,
    desk.copy('photo.heic', 'ছবি 📷 100% #1.heic'),
    desk.copy('clip.mkv'),
    desk.write('letter.jpg', 'Dear Sami'),
    desk.path('Trip'),
  );
  await expect(title(app)).toHaveText('3 files to convert');
  await expect(page.locator('.left-out')).toHaveText(
    'Left out: letter.jpg, because this room only knows photos, videos and sound.',
  );
  await page.screenshot({ path: 'test-results/real/ready.png' });

  await press(app, 'Convert all 3');
  await expect(title(app)).toHaveText('All 3 files are ready', { timeout: ENDED });
  await page.screenshot({ path: 'test-results/real/done.png' });
  await expect(row(app, 'ছবি')).toContainText('Checked. Opens at');
  await expect(row(app, 'clip.mp4')).toContainText('Checked. 2 s, sound and picture match.');
  expect(desk.made().sort()).toEqual(['Trip', 'clip.mp4', 'ছবি 📷 100% #1.jpg']);
  expect(readdirSync(desk.path('Trip')).sort()).toEqual(['inside.jpg', 'inside.png']);
  await expect(page.getByText('Saved next to the originals.')).toBeVisible();

  await press(app, 'Show ছবি 📷 100% #1.jpg');
  expect(markedInExplorer(desk.folder)).toEqual([desk.path('ছবি 📷 100% #1.jpg')]);

  await press(app, 'History');
  await expect(page.locator('.panel')).toContainText('Today');
  await expect(row(app, 'clip.mp4')).toContainText('Converted to MP4');
  await page.screenshot({ path: 'test-results/real/history.png' });
});

test('a job is stopped and tried again', async ({ desk, app }) => {
  drop(app, desk.video('long.mp4', 6));
  await app.page.getByRole('combobox', { name: 'Convert long.mp4 to' }).selectOption('webm');
  await press(app, 'Convert it');
  await expect(row(app, 'long.mp4')).toContainText(/Converting to WebM, [1-9]\d?%/, {
    timeout: ENDED,
  });
  expect(desk.made()).toEqual(['long.webm.partial']);
  await app.page.screenshot({ path: 'test-results/real/converting.png' });

  await app.page.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(row(app, 'long.mp4')).toContainText('Stopped. Your original is safe.');
  await expect.poll(desk.made).toEqual([]);

  await press(app, 'Try again');
  await expect(title(app)).toHaveText('Your file is ready', { timeout: ENDED });
  expect(desk.made()).toEqual(['long.webm']);
});

test('files and a folder are chosen in the dialogs of Windows', async ({ desk, app }) => {
  const [png, wav] = [desk.copy('photo.png'), desk.copy('tone.wav')];
  await press(app, 'Choose files');
  expect(await answerFiles(app, png, wav)).toBe('Choose files to convert');
  await expect(title(app)).toHaveText('2 files to convert');

  mkdirSync(desk.path('New'));
  await press(app, 'Settings');
  await app.page.getByLabel('In one folder').click();
  expect(await answerFolder(app, desk.path('New'))).toBe('Choose where new files go');
  await expect(app.page.locator('.panel')).toContainText('New');
  await press(app, 'Back to Convert');
  await press(app, 'Convert all 2');
  await expect(title(app)).toHaveText('Both files are ready', { timeout: ENDED });
  await expect(app.page.getByText('Saved in New.')).toBeVisible();
  expect(readdirSync(desk.path('New')).sort()).toEqual(['photo.jpg', 'tone.mp3']);
});

test('copied files and a copied picture can be pasted', async ({ desk, app }) => {
  const { page } = app;
  const picture = desk.copy('photo.png');
  await whileCopied({ text: 'only words' }, async () => {
    await page.keyboard.press('Control+V');
    await expect(page.locator('.left-out')).toContainText('Nothing to paste.');
  });
  await whileCopied({ paths: [desk.copy('photo.jpg')] }, async () => {
    await page.keyboard.press('Control+V');
    await expect(title(app)).toHaveText('1 file to convert');
  });
  await expect(row(app, 'photo.jpg')).toBeVisible();
  await whileCopied({ picture }, async () => {
    await page.keyboard.press('Control+V');
    await expect(title(app)).toHaveText('2 files to convert');
  });
  await expect(row(app, 'Pasted picture.png')).toBeVisible();
});

test('a folder that is gone does not end the work', async ({ desk }) => {
  const settings = { welcomed: true, folder: desk.path('Gone') };
  const app = await Quintray.open({ settings });
  await app.pretendFocus(true);
  drop(app, desk.copy('photo.jpg'));
  await press(app, 'Convert it');
  await expect(row(app, 'photo.jpg')).toContainText(
    `Not saved. The folder ${desk.path('Gone')} is not there any more. Your original is safe.`,
  );
  await app.page.screenshot({ path: 'test-results/real/no-folder.png' });
  mkdirSync(desk.path('New'));
  await press(app, 'Save elsewhere');
  await answerFolder(app, desk.path('New'));
  await expect(title(app)).toHaveText('Your file is ready', { timeout: ENDED });
  expect(existsSync(desk.path('New/photo.png'))).toBe(true);
  await app.close();
});

test('the engines are found, and one that is missing is explained', async ({ desk, app }) => {
  await press(app, 'Settings');
  await expect(app.page.locator('.panel')).toContainText('9.1');
  await expect(app.page.locator('.panel')).toContainText('7.1.2-39');
  await app.page.screenshot({ path: 'test-results/real/settings.png' });

  const without = await Quintray.open({ engines: desk.folder, settings: { welcomed: true } });
  await without.pretendFocus(true);
  drop(without, desk.copy('photo.jpg'));
  await press(without, 'Convert it');
  await expect(row(without, 'photo.jpg')).toContainText(/is missing or does not start/);
  await press(without, 'What to do');
  await expect(without.page.locator('.panel')).toContainText('ImageMagick');
  await without.page.screenshot({ path: 'test-results/real/no-engine.png' });
  await without.close();
});

test('nothing of the browser or of the tests is left in the window', async ({ app }) => {
  const { page } = app;
  expect(await page.evaluate(() => 'standIn' in window)).toBe(false);
  const swallowed = (type: string, init: object) =>
    page.evaluate(
      ([type, init]) => {
        const Kind = type === 'keydown' ? KeyboardEvent : MouseEvent;
        const event = new Kind(type, { ...init, bubbles: true, cancelable: true });
        return !document.body.dispatchEvent(event);
      },
      [type, init] as const,
    );
  expect(await swallowed('keydown', { key: 'F5', code: 'F5' })).toBe(true);
  expect(await swallowed('keydown', { key: 'r', code: 'KeyR', ctrlKey: true })).toBe(true);
  expect(await swallowed('contextmenu', {})).toBe(true);
});

test('text is as large as Windows says', async ({ app }) => {
  const read = `
    $size = (Get-ItemProperty HKCU:\\Software\\Microsoft\\Accessibility -ErrorAction SilentlyContinue).TextScaleFactor
    if ($size) { $size } else { 100 }`;
  const size = Number(execFileSync('powershell', ['-NoProfile', '-Command', read]));
  const dots = await app.page.evaluate(() => window.devicePixelRatio);
  // The zoom comes on top of the scale of the screen, which is 1, 1.25, 1.5 and so on.
  expect(Math.abs((dots / (size / 100)) % 0.25)).toBeLessThan(0.01);
});

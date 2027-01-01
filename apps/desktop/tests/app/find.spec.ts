import { mkdtempSync, readdirSync, readFileSync, renameSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { type Desk, press, row, test, title } from './desk';
import { expect, Quintray } from './quintray';
import { answerFiles, answerFolder, drop, markedInExplorer } from './windows';

const settings = { welcomed: true, indexOnBattery: true };
test.use({ settings });

const panel = (app: Quintray) => app.page.locator('.panel');
const seen = (app: Quintray, name: string) =>
  app.page.screenshot({ path: `test-results/find/${name}.png` });
const room = (app: Quintray) =>
  app.page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
const field = (app: Quintray) => app.page.getByLabel('Search your files');
const ask = (app: Quintray, words: string) => field(app).fill(words);
const says = (app: Quintray, name: string) => row(app, name).locator('.says').first();
/** Everything is read. */
const isRead = async (app: Quintray, files: string) => {
  await ask(app, '');
  await expect(panel(app)).toContainText(`${files} can be searched`, { timeout: 30_000 });
  await expect(app.page.locator('.index-line')).toHaveCount(0);
};

const CHAT = `12/03/2026, 21:14 - Sami: is paging in the midterm or only deadlock?
12/03/2026, 21:15 - Nadia: both, and bring a calculator
14/03/2026, 09:02 - Sami: মিডটার্ম কবে?
`;

/** What a student keeps: lectures, code and a chat, in English and in Bangla. */
function notes(desk: Desk): string {
  const folder = desk.project('পড়াশোনা 2026', {
    'code/Alloc.java':
      'class Alloc {\n  int last;\n\n  int next_fit(int size) {\n    return last;\n  }\n}\n',
    'code/run.bat': 'rem starts the simulation of the elevator\r\n',
    'WhatsApp Chat with OS study.txt': CHAT,
  });
  for (const name of ['notes.pdf', 'bangla.pdf', 'letter.docx', 'slides.pptx']) {
    desk.copy(name, `পড়াশোনা 2026/${name}`);
  }
  return folder;
}
const all = (folder: string) => readdirSync(folder, { recursive: true }).sort();

test('a folder is read, and words are found where they stand', async ({ desk, app }) => {
  const folder = notes(desk);
  const before = all(folder);
  await room(app);
  await expect(panel(app)).toContainText('The list is not encrypted');
  drop(app, folder);
  await isRead(app, '7 files');

  await ask(app, 'planner');
  await expect(row(app, 'notes.pdf')).toContainText('Page 2');
  await expect(row(app, 'letter.docx')).toBeVisible();
  await app.houseAtRest();
  expect((await app.stats()).house.library).toMatchObject({ word: 'planner' });
  await seen(app, 'results');

  // The page of the PDF itself, with the word marked on it.
  await says(app, 'notes.pdf').click();
  await expect(title(app)).toHaveText('notes.pdf');
  await expect(app.page.locator('.found-sheet img')).toBeVisible();
  await expect(app.page.locator('.found-sheet i').first()).toBeInViewport();
  await seen(app, 'page');
  await press(app, 'Back');
  await expect(field(app)).toHaveValue('planner');

  await ask(app, 'next_fit');
  await expect(row(app, 'Alloc.java')).toContainText('Line 4');
  await ask(app, 'মিডটার্ম');
  await expect(row(app, 'WhatsApp Chat')).toContainText('14 March 2026');
  await ask(app, 'বাংলাদেশ');
  await says(app, 'bangla.pdf').click();
  await expect(app.page.locator('.found-sheet i').first()).toBeVisible();
  await seen(app, 'bangla');
  await press(app, 'Back');
  expect(all(folder)).toEqual(before);
});

test('a program that was found is not started, and Explorer shows it', async ({ desk, app }) => {
  const folder = notes(desk);
  await room(app);
  drop(app, folder);
  await isRead(app, '7 files');
  await ask(app, 'elevator');
  await press(app, 'Open run.bat');
  await expect(panel(app)).toContainText('Opening run.bat would run it');
  expect(markedInExplorer(path.join(folder, 'code'))).toEqual([path.join(folder, 'code/run.bat')]);
});

test('what changes in the folder is found without a button', async ({ desk, app }) => {
  const folder = notes(desk);
  await room(app);
  await press(app, 'Choose a folder');
  await answerFolder(app, folder);
  await isRead(app, '7 files');
  await ask(app, 'semaphore');
  await expect(panel(app)).toContainText('Nothing says “semaphore”');

  // A new file, and the answer comes by itself.
  desk.write('পড়াশোনা 2026/week 6.md', '# Week 6\n\nA semaphore counts who may go in.\n');
  await expect(row(app, 'week 6.md')).toContainText('Line 3', { timeout: 20_000 });
  // It is changed.
  desk.write('পড়াশোনা 2026/week 6.md', '# Week 6\n\nA monitor does the same.\n');
  await expect(row(app, 'week 6.md')).toHaveCount(0, { timeout: 20_000 });
  await ask(app, 'monitor');
  await expect(row(app, 'week 6.md')).toBeVisible();
  // It gets another name, and then it is deleted.
  desk.bin('পড়াশোনা 2026/week 6.md');
  await expect(row(app, 'week 6.md')).toHaveCount(0, { timeout: 20_000 });
  // The whole folder gets another name.
  await ask(app, 'planner');
  await expect(row(app, 'notes.pdf')).toBeVisible();
  renameSync(folder, `${folder} old`);
  await press(app, 'Where Quintray looks');
  await expect(panel(app)).toContainText('Not there now', { timeout: 20_000 });
  renameSync(`${folder} old`, folder);
  await press(app, 'Back to searching');
  await press(app, 'Where Quintray looks');
  await expect(panel(app)).toContainText('7 files can be found');
  // And it is followed again.
  await press(app, 'Back to searching');
  await ask(app, 'semaphore');
  desk.write('পড়াশোনা 2026/week 7.md', 'Another semaphore.\n');
  await expect(row(app, 'week 7.md')).toBeVisible({ timeout: 20_000 });
});

test('photos are read only where somebody has switched it on', async ({ desk, app }) => {
  test.setTimeout(120_000);
  const folder = desk.project('Boards', { 'list.txt': 'bread and milk\n' });
  desk.copy('page-photo.jpg', 'Boards/board.jpg');
  desk.copy('scan.pdf', 'Boards/scan.pdf');
  await room(app);
  drop(app, folder);
  await isRead(app, '1 file');
  await press(app, 'Where Quintray looks');
  await expect(panel(app)).toContainText('2 photos and scans in here');
  await app.page.getByRole('switch', { name: /^Read photos and scans/ }).click();
  await press(app, 'Back to searching');
  await isRead(app, '3 files');
  await ask(app, '"without a circle"');
  await expect(row(app, 'board.jpg')).toBeVisible();
  await expect(row(app, 'scan.pdf')).toContainText('Page 1');
  await says(app, 'board.jpg').click();
  await expect(app.page.locator('.found-sheet img')).toBeVisible();
  await seen(app, 'photo');
});

test('a chat alone is enough, and all of it can be forgotten', async ({ desk }) => {
  const data = mkdtempSync(path.join(tmpdir(), 'quintray-test-'));
  const chat = desk.write('WhatsApp Chat with Nadia.txt', CHAT);
  const open = async () => {
    const app = await Quintray.open({ data, settings });
    await app.pretendFocus(true);
    await room(app);
    return app;
  };
  let app = await open();
  await press(app, 'Add a chat or a single file');
  await answerFiles(app, chat);
  await isRead(app, '1 file');
  await app.close({ keepData: true });

  // It goes on while Quintray is closed, and is found at the next start.
  desk.write('WhatsApp Chat with Nadia.txt', `${CHAT}15/03/2026, 10:00 - Nadia: room 402\n`);
  app = await open();
  await ask(app, 'room 402');
  await expect(row(app, 'WhatsApp Chat')).toContainText('15 March 2026', { timeout: 20_000 });
  await press(app, 'Where Quintray looks');
  await press(app, 'Forget everything');
  await press(app, 'Forget everything');
  await expect(panel(app)).toContainText('Choose where Quintray may look');
  await app.close({ keepData: true });
  const left = readdirSync(data).filter((name) => name.startsWith('search'));
  for (const name of left) {
    expect(readFileSync(path.join(data, name)).includes('calculator'), name).toBe(false);
  }
  expect(left).toContain('search.db');
  app = await open();
  await expect(panel(app)).toContainText('Choose where Quintray may look');
  await app.close();
});

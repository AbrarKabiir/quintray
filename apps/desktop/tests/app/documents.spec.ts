import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { press, row, test, title } from './desk';
import { ENGINES, expect, Quintray } from './quintray';
import { copiedText, drop, whileCopied } from './windows';

test.use({ settings: { welcomed: true } });

/** Reading a page and starting an Office program take their time. */
const ENDED = 90_000;

const want = (app: Quintray, name: string) =>
  app.page.getByRole('radio', { name, exact: true }).click();
const main = (app: Quintray) => app.page.locator('.panel .main');
const print = (app: Quintray, number: number) =>
  app.page.getByRole('option', { name: new RegExp(`^Page ${number}(,|$)`) });
const seen = (app: Quintray, name: string) =>
  app.page.screenshot({ path: `test-results/documents/${name}.png` });
/** What stands on the desk in the house. */
const office = async (app: Quintray) => {
  await app.houseAtRest();
  return (await app.stats()).house.desk;
};
/** qpdf counts, so Quintray's own word is not taken for it. */
const pages = (file: string) =>
  Number(
    execFileSync(path.join(ENGINES, 'qpdf/qpdf.exe'), ['--show-npages', file], {
      encoding: 'utf8',
    }),
  );

test('PDFs are put in order and joined', async ({ desk, app }) => {
  drop(app, desk.copy('notes.pdf', 'পাঠ 1.pdf'), desk.copy('turned.pdf'), desk.copy('locked.pdf'));
  await expect(title(app)).toHaveText('What do your 2 PDFs need?');
  await expect(app.page.locator('.left-out')).toContainText('Left out: locked.pdf.');
  await expect(main(app)).toHaveText('Join into one PDF, 6 pages');
  await press(app, 'Move turned.pdf up');
  expect((await office(app)).papers).toEqual(['PDF turned', 'PDF পাঠ 1']);
  await seen(app, 'to-join');
  await main(app).click();
  await expect(title(app)).toHaveText('Your PDF is ready', { timeout: ENDED });
  expect((await office(app)).bound).toBe(true);
  await seen(app, 'joined');
  const [made = ''] = desk.made();
  expect(desk.made()).toHaveLength(1);
  expect(pages(desk.path(made))).toBe(6);
});

test('pages are chosen, turned and left out', async ({ desk, app }) => {
  const { page } = app;
  drop(app, desk.copy('notes.pdf'));
  await want(app, 'Pages');
  await expect(print(app, 3).locator('img')).toBeVisible();
  // Edge opens a magnifier when Ctrl is tapped twice over a picture, and it takes every click.
  // The window of Quintray must not do that.
  for (const number of [1, 2]) {
    await print(app, number).hover();
    await page.keyboard.press('Control');
    await page.keyboard.press('Control');
    await print(app, number).click({ modifiers: ['Control'] });
  }
  await page.waitForTimeout(700);
  await expect(page.locator('[role=option][aria-selected=true]')).toHaveCount(2);
  await print(app, 1).click();
  await expect(page.locator('[role=option][aria-selected=true]')).toHaveCount(1);
  await press(app, 'Turn');
  await print(app, 2).click();
  await press(app, 'Leave out');
  await seen(app, 'pages');
  await expect(main(app)).toHaveText('Save the new PDF, 2 pages');
  await main(app).click();
  await expect(title(app)).toHaveText('Your new PDF is ready', { timeout: ENDED });
  const [made = ''] = desk.made();
  expect(pages(desk.path(made))).toBe(2);
});

test('a PDF is cut, made smaller and turned into pictures', async ({ desk, app }) => {
  drop(app, desk.copy('notes.pdf'));
  await want(app, 'Split');
  await expect(main(app)).toHaveText('Make 3 PDFs');
  await main(app).click();
  await expect(title(app)).toHaveText('Your PDFs are ready', { timeout: ENDED });
  const [parts = ''] = desk.made();
  const each = readdirSync(desk.path(parts));
  expect(each.map((name) => pages(desk.path(`${parts}/${name}`)))).toEqual([1, 1, 1]);

  await press(app, 'Do something else');
  await want(app, 'Pictures');
  await main(app).click();
  await expect(title(app)).toHaveText('Your pictures are ready', { timeout: ENDED });
  const pictures = desk.made().find((name) => name !== parts) ?? '';
  expect(readdirSync(desk.path(pictures)).filter((name) => name.endsWith('.jpg'))).toHaveLength(3);

  await press(app, 'Do something else');
  await want(app, 'Shrink');
  await main(app).click();
  await expect(app.page.locator('.rows')).toContainText(/smaller|small/, { timeout: ENDED });
  await seen(app, 'shrunk');
});

test('a scan becomes text that can be copied', async ({ desk, app }) => {
  drop(app, desk.copy('scan.pdf'));
  await expect(main(app)).toHaveText('Read it');
  await app.page.getByRole('checkbox', { name: 'Bangla' }).check();
  expect((await office(app)).open).toBe(true);
  await main(app).click();
  await expect(title(app)).toHaveText('Your scan, as text', { timeout: ENDED });
  await seen(app, 'read');
  // The house shows the scan and its text.
  expect((await office(app)).papers).toEqual(['SCAN scan', expect.stringMatching(/^TEXT/)]);
  const [made = ''] = desk.made();
  const file = readFileSync(desk.path(made), 'utf8');
  expect(file).toContain('Graphs and trees');
  expect(file).toContain('(?)');
  await whileCopied({ text: 'before' }, async () => {
    await press(app, 'Copy the text');
    await expect(main(app)).toHaveText('Copied');
    // The words alone, without the marks that the file has.
    expect(copiedText()).toMatch(/^Graphs and trees\r?\n/);
    expect(copiedText()).toContain('বাংলাদেশ');
    expect(copiedText()).not.toContain('(?)');
  });
});

test('a program that hangs with the clipboard does not make the button silent', async ({
  desk,
  app,
}) => {
  drop(app, desk.copy('scan.pdf'));
  await expect(main(app)).toHaveText('Read it');
  await main(app).click();
  await expect(title(app)).toHaveText('Your scan, as text', { timeout: ENDED });
  await whileCopied({ text: 'before', hangs: true }, async () => {
    await press(app, 'Copy the text');
    await expect(app.page.locator('.panel')).toContainText('Windows did not let Quintray copy it');
  });
});

test('reading is stopped, and nothing is left behind', async ({ desk, app }) => {
  drop(app, desk.copy('scan.pdf'));
  await expect(main(app)).toHaveText('Read it');
  await main(app).click();
  await expect(title(app)).toHaveText('Reading');
  await press(app, /^Stop$/);
  await expect(title(app)).toHaveText('Stopped');
  await expect.poll(desk.made).toEqual([]);
});

test('photos of pages become one PDF', async ({ desk, app }) => {
  drop(app, desk.copy('page-photo.jpg'));
  await press(app, 'Documents');
  drop(app, desk.copy('page-photo.jpg', 'page 2.jpg'));
  await want(app, 'One PDF');
  await main(app).click();
  await expect(title(app)).toHaveText('Your PDF is ready', { timeout: ENDED });
  expect(pages(desk.path(desk.made()[0] ?? ''))).toBe(1);
});

test('a Word file becomes a PDF without Microsoft Office', async ({ desk }) => {
  const libre = path.resolve(ENGINES, '../libreoffice/program');
  const app = await Quintray.open({ settings: { welcomed: true }, libre });
  drop(app, desk.copy('letter.docx'));
  await main(app).click();
  await expect(title(app)).toHaveText('May Quintray use Word?');
  await press(app, 'Use LibreOffice');
  await expect(title(app)).toHaveText('Your PDF is ready', { timeout: ENDED });
  expect(pages(desk.path('letter.pdf'))).toBe(2);
  await seen(app, 'letter');
  await app.close();
});

// `npm run test:offline` leaves this one out: Word goes online by itself (ADR 17).
test('a PDF becomes a Word file, with a report @office', async ({ desk, app }) => {
  const { page } = app;
  drop(app, desk.copy('notes.pdf'));
  await expect(main(app)).toHaveText('Turn it into Word');
  await main(app).click();
  await expect(title(app)).toHaveText('May Quintray use Word?');
  await seen(app, 'may-i');
  await press(app, 'Yes, use it');
  await expect(row(app, 'notes.pdf')).toContainText('Word is at work');
  await expect(title(app)).toHaveText('Your Word file is ready', { timeout: ENDED });
  await expect(page.locator('.report')).toContainText('3 of 3');
  await seen(app, 'report');
  expect(desk.made()).toEqual(['notes.docx']);
  // The answer is remembered.
  await press(app, 'Settings');
  await expect(page.getByRole('switch', { name: /Microsoft Office/ })).toHaveAttribute(
    'aria-checked',
    'true',
  );
});

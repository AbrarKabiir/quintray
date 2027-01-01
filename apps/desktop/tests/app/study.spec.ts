import { mkdtempSync, readdirSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { type Desk, press, row, test, title } from './desk';
import { expect, Quintray } from './quintray';
import { answerFiles, answerFolder, drop } from './windows';

const settings = { welcomed: true, indexOnBattery: true };
test.use({ settings });

const panel = (app: Quintray) => app.page.locator('.panel');
const seen = (app: Quintray, name: string) =>
  app.page.screenshot({ path: `test-results/study/${name}.png` });
const climb = (app: Quintray) =>
  app.page.getByRole('navigation').getByRole('button', { name: 'Study' }).click();
const tray = (app: Quintray, name: string) =>
  app.page.getByRole('radio', { name, exact: true }).click();
const question = (app: Quintray) => app.page.locator('.question');
const attic = async (app: Quintray) => {
  await app.houseAtRest();
  return (await app.stats()).house.attic;
};

/** As Anki writes it with "Notes in Plain Text". */
const FROM_ANKI = `#separator:tab
#html:true
#tags column:3
What is a race condition?\tTwo threads, and the result <b>depends</b> on who is faster.\tos
ডেডলক কী?\tদুটি কাজ একে অপরের জন্য অপেক্ষা করে।\tos bangla
Only a question\t\t
`;

/** So many days from now, as a calendar writes it. */
const inDays = (days: number) => {
  const day = new Date();
  day.setDate(day.getDate() + days);
  const two = (n: number) => String(n).padStart(2, '0');
  return `${day.getFullYear()}${two(day.getMonth() + 1)}${two(day.getDate())}`;
};
const entry = (id: string, title: string, day: number) =>
  `BEGIN:VEVENT\r\nUID:${id}\r\nSUMMARY:${title}\r\nDTSTART;VALUE=DATE:${inDays(day)}\r\nEND:VEVENT\r\n`;
const calendar = (...entries: string[]) =>
  `BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Moodle\r\n${entries.join('')}END:VCALENDAR\r\n`;

/** Opens the same data again and again, as on another evening. */
async function evenings(desk: Desk, ...each: ((app: Quintray, desk: Desk) => Promise<void>)[]) {
  const data = mkdtempSync(path.join(tmpdir(), 'quintray-test-'));
  for (const [i, evening] of each.entries()) {
    const app = await Quintray.open({ data, settings });
    try {
      await app.pretendFocus(true);
      await climb(app);
      await evening(app, desk);
    } finally {
      await app.close({ keepData: i + 1 < each.length });
    }
  }
}

test('a study day, from the first card to the cap in the air', async ({ desk }) => {
  test.setTimeout(120_000);
  await evenings(
    desk,
    async (app) => {
      await expect(title(app)).toHaveText('No cards yet');
      expect(await attic(app)).toMatchObject({ board: 'What do you want to remember?', hand: 0 });

      // One is written by hand, and its answer has to be typed.
      await press(app, 'Make a card');
      await app.page.getByLabel('Question').fill('−18 in 8 bits?');
      await app.page.getByRole('textbox', { name: 'Answer', exact: true }).fill('11101110');
      await app.page.getByLabel('How to get there, if it helps').fill('00010010\n11101101 + 1');
      await app.page.getByRole('switch', { name: /^Type the answer/ }).click();
      await press(app, 'Keep this card');
      await expect(title(app)).toHaveText('1 card');

      // Two come from Anki.
      drop(app, desk.write('os.txt', FROM_ANKI));
      await expect(panel(app)).toContainText('2 cards added, 1 line has no question or no answer.');
      await expect(row(app, 'ডেডলক কী?')).toContainText('os, bangla');
      await expect(row(app, 'What is a race condition?')).toContainText('the result depends on');

      // The calendar opens its own page.
      drop(app, desk.write('moodle.ics', calendar(entry('a', 'Quiz 5', 0), entry('b', 'Lab', 2))));
      await expect(title(app)).toHaveText('2 deadlines to come');
      await expect(row(app, 'Quiz 5')).toContainText('Today');
      await expect(app.page.locator('header')).toContainText('3 cards and 1 deadline today.');

      await tray(app, 'Today');
      await expect(question(app)).toHaveText('−18 in 8 bits?');
      await app.page.getByLabel('Your answer').fill('1110 1110');
      await app.page.keyboard.press('Enter');
      await expect(app.page.locator('.verdict')).toHaveText('Right, 1110 1110');
      expect(await attic(app)).toMatchObject({ answer: '11101110', hand: 3, turned: true });
      await seen(app, 'answer');
      await app.page.keyboard.press('Enter');
      await expect(title(app)).toHaveText('2 cards left today');
    },
    // Quintray was ended like in the Task Manager. The answer from before is still there.
    async (app) => {
      await expect(title(app)).toHaveText('2 cards left today');
      expect(await attic(app)).toMatchObject({ hand: 2, pile: 1 });
      for (const left of ['1 card left today', 'Done for today']) {
        await press(app, 'Show the answer');
        await expect(app.page.locator('.grades')).toBeVisible();
        await app.page.keyboard.press('3');
        await expect(title(app)).toHaveText(left);
      }
      expect(await attic(app)).toMatchObject({ hand: 0, pile: 3, flights: 1 });
      await expect(panel(app)).toContainText('Quiz 5 is due today.');
      await expect(app.page.locator('header')).toContainText('1 deadline today.');
      await seen(app, 'done');
      await tray(app, 'Deadlines');
      await press(app, 'Quiz 5 is done');
      await expect(app.page.locator('header')).not.toContainText('deadline');
    },
    async (app) => {
      await expect(title(app)).toHaveText('Done for today');
      expect(await attic(app)).toMatchObject({ pile: 3, flights: 0 });
      await tray(app, 'Deadlines');
      await expect(title(app)).toHaveText('1 deadline to come');
      await expect(panel(app)).toContainText('1 done');
    },
  );
});

test('a card from a found page knows the way back', async ({ desk, app }) => {
  const folder = desk.project('OS', { 'week 5.md': '# Week 5\n\nThe planner picks a thread.\n' });
  desk.copy('notes.pdf', 'OS/notes.pdf');
  await app.page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
  drop(app, folder);
  await expect(panel(app)).toContainText('2 files can be searched', { timeout: 30_000 });
  await app.page.getByLabel('Search your files').fill('planner');
  await row(app, 'notes.pdf').locator('.says').first().click();
  await expect(app.page.locator('.found-sheet img')).toBeVisible();
  await press(app, 'Make a card from this');
  await expect(panel(app)).toContainText('From notes.pdf, page 2. The card keeps the way back.');
  await expect(app.page.getByRole('textbox', { name: 'Answer', exact: true })).toHaveValue(
    /planner/,
  );
  await app.page.getByLabel('Question').fill('Who picks the next thread?');
  await seen(app, 'from-page');
  await press(app, 'Keep this card');

  await tray(app, 'Today');
  await press(app, 'Show the answer');
  await press(app, 'notes.pdf, page 2');
  await expect(app.page.locator('.found-sheet img')).toBeVisible();
  await press(app, 'Back');
  // The answer is still shown, and it can be graded.
  await expect(app.page.locator('.grades')).toBeVisible();
});

test('practice makes cards of what goes wrong, and they go to Anki', async ({ desk, app }) => {
  await climb(app);
  await tray(app, 'Practise');
  for (const topic of ['Bases', 'Floats', 'Subnets', 'Logic']) {
    await tray(app, topic);
    await expect(question(app)).toBeVisible();
    await app.page.locator('.own-answer').fill('nonsense');
    await press(app, 'Check it');
    await expect(app.page.locator('.steps li').first()).toBeVisible();
    await expect(panel(app)).toContainText('This question is a card now, with these steps.');
  }
  const { board, answer } = await attic(app);
  expect(board).toBe(await question(app).innerText());
  expect(answer).toBe(await app.page.locator('.answer').innerText());
  await seen(app, 'practice');

  await tray(app, 'Cards');
  await expect(title(app)).toHaveText('4 cards');
  await press(app, 'Save all for Anki');
  await answerFolder(app, desk.folder);
  await expect(panel(app)).toContainText('Saved. In Anki, choose “Import File”.');
  const [made = '', ...others] = readdirSync(desk.folder);
  expect(others).toEqual([]);
  const lines = readFileSync(path.join(desk.folder, made), 'utf8').trim().split('\n');
  expect(lines.filter((line) => !line.startsWith('#')).length).toBeGreaterThanOrEqual(4);

  // The same file once more brings nothing twice.
  await press(app, 'Bring cards in');
  await answerFiles(app, path.join(desk.folder, made));
  await expect(panel(app)).toContainText('No new cards, 4 were there already.');
  await expect(title(app)).toHaveText('4 cards');
});

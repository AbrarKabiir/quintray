import { execFileSync } from 'node:child_process';
import { mkdirSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { press, row, test, title } from './desk';
import { ENGINES, expect, Quintray } from './quintray';
import { drop } from './windows';

test.use({ settings: { welcomed: true } });

const ENDED = 90_000;
const main = (app: Quintray) => app.page.locator('.panel .main');
const seen = (app: Quintray, name: string) =>
  app.page.screenshot({ path: `test-results/share/${name}.png` });
const room = (app: Quintray) =>
  app.page.getByRole('navigation').getByRole('button', { name: 'Share' }).click();
const limit = async (app: Quintray, text: string) => {
  await app.page.getByLabel('At most').fill(text);
  await app.page.getByLabel('At most').blur();
};
/** What the scale in the house shows. */
const scale = async (app: Quintray) => {
  await app.houseAtRest();
  return (await app.stats()).house.scale;
};
const only = (made: string[]) => {
  expect(made).toHaveLength(1);
  return made[0] ?? '';
};
/** ImageMagick looks for the notes, so Quintray's own word is not taken for it. */
const notes = (file: string) =>
  execFileSync(
    path.join(ENGINES, 'imagemagick/magick.exe'),
    ['identify', '-format', '%w %h|%[EXIF:Model]|%[EXIF:GPSLatitude]', file],
    { encoding: 'utf8' },
  );

test('a photo gets small enough for the place, and forgets where it was made', async ({
  desk,
  app,
}) => {
  await room(app);
  const photo = desk.photo('রাতের ছবি.jpg');
  expect(notes(photo)).not.toMatch(/\|\|/);
  drop(app, photo);
  await expect(title(app)).toHaveText('Make your photo fit');
  await app.page.getByRole('radio', { name: 'WhatsApp' }).click();
  expect(await scale(app)).toMatchObject({ number: '64 MB', stamped: false });
  await limit(app, '800 kb');
  expect(await scale(app)).toMatchObject({ number: '800 KB', stamped: false });
  await seen(app, 'photo-limit');
  await main(app).click();
  await expect(title(app)).toHaveText('Ready to send', { timeout: ENDED });
  await seen(app, 'photo-ready');
  const made = desk.path(only(desk.made()));
  const { size } = statSync(made);
  expect(size).toBeLessThanOrEqual(800_000);
  expect(size).toBeGreaterThan(400_000);
  expect(notes(made)).toMatch(/^\d+ \d+\|\|$/);
  expect(await scale(app)).toMatchObject({ stamped: true });
});

test('a video fits, and the other files beside it too', async ({ desk, app }) => {
  await room(app);
  drop(app, desk.video('lecture.mp4', 20), desk.copy('phone.mov'), desk.copy('notes.pdf'));
  await expect(title(app)).toHaveText('Make your 3 files fit');
  await limit(app, '1 mb');
  await main(app).click();
  await expect(title(app)).toHaveText(/ready/, { timeout: ENDED });
  await seen(app, 'three');
  await expect(app.page.locator('.rows .failed')).toHaveCount(0);
  for (const name of desk.made()) {
    expect(statSync(desk.path(name)).size, name).toBeLessThanOrEqual(1_000_000);
  }
  expect(desk.made().join()).toContain('lecture');
});

test('what cannot get that small says so, and saves nothing before it is asked', async ({
  desk,
  app,
}) => {
  await room(app);
  drop(app, desk.copy('notes.pdf'));
  await limit(app, '10 kb');
  await main(app).click();
  await expect(title(app)).toHaveText('It cannot get that small', { timeout: ENDED });
  expect(desk.made()).toEqual([]);
  const least = (await app.page.locator('.weight').textContent()) ?? '';
  expect(await scale(app)).toMatchObject({ number: least, stamped: false });
  await seen(app, 'cannot');
  await press(app, 'Choose another limit');
  await expect(app.page.getByLabel('At most')).toHaveValue('10 KB');
  await limit(app, 'any size');
  await expect(app.page.locator('.waits')).toBeVisible();
});

const CODE = {
  'report.md': '# Lab 3',
  'src/main.c': 'int main(void) { return 0; }',
  'src/ছবি.txt': 'বাংলা',
  '.env': 'PASSWORD=not-a-real-one',
  '.git/HEAD': 'ref: refs/heads/main',
  'node_modules/left-pad/index.js': 'module.exports = 1',
};

test('an assignment is packed without what should stay at home', async ({ desk, app }) => {
  await room(app);
  const folder = desk.project('Lab 3', CODE);
  mkdirSync(path.join(folder, 'empty'));
  drop(app, folder);
  await expect(title(app)).toHaveText('Pack your assignment');
  await app.page.getByLabel('Your id').fill('2211043');
  await app.page.getByLabel('Course').fill('CSE321');
  await app.page.getByLabel('Task').fill('Lab3');
  await expect(row(app, '.env')).toContainText('passwords');
  await expect(row(app, 'node_modules')).toBeVisible();
  await expect(main(app)).toHaveText('Pack 3 files');
  await seen(app, 'assignment');
  await main(app).click();
  await expect(title(app)).toHaveText('Ready to hand in', { timeout: ENDED });
  await seen(app, 'assignment-ready');
  expect(await scale(app)).toMatchObject({ stamped: true });
  expect(only(desk.made())).toBe('2211043_CSE321_Lab3.zip');

  // Windows unpacks it, as the teacher would.
  const out = path.join(app.data, 'unpacked');
  const quoted = (text: string) => `'${text.replaceAll("'", "''")}'`;
  const unpack = `Expand-Archive -LiteralPath ${quoted(desk.path('2211043_CSE321_Lab3.zip'))} -DestinationPath ${quoted(out)}`;
  execFileSync('powershell', ['-NoProfile', '-Command', unpack], { timeout: 60_000 });
  const files = readdirSync(out, { recursive: true, withFileTypes: true }).filter((one) =>
    one.isFile(),
  );
  expect(files.map(({ name }) => name).toSorted()).toEqual(['main.c', 'report.md', 'ছবি.txt']);
  expect(readFileSync(path.join(out, 'src/ছবি.txt'), 'utf8')).toBe('বাংলা');
});

test('own limits and names are still there after a restart', async () => {
  const settings = { welcomed: true };
  let app = await Quintray.open({ settings });
  await app.pretendFocus(true);
  await app.page.keyboard.press('Control+k');
  await app.page.keyboard.type('limits');
  await app.page.keyboard.press('Enter');
  const portal = app.page.getByLabel('Limit of University portal');
  await portal.fill('7.5');
  await portal.press('Enter');
  await expect(portal).toHaveValue('7.5 MB');
  await app.page.getByLabel('Pattern of the name').fill('{task}-{id}');
  await expect(app.page.locator('.pattern')).toContainText('Looks like Lab3-2211043.zip');
  await press(app, 'Back to Convert');
  const { data } = app;
  await app.close({ keepData: true });

  app = await Quintray.open({ data });
  try {
    await app.pretendFocus(true);
    await app.page.keyboard.press('Control+k');
    await app.page.keyboard.type('limits');
    await app.page.keyboard.press('Enter');
    await expect(app.page.getByLabel('Limit of University portal')).toHaveValue('7.5 MB');
    await expect(app.page.getByLabel('Pattern of the name')).toHaveValue('{task}-{id}');
    await seen(app, 'after-a-restart');
  } finally {
    await app.close();
  }
});

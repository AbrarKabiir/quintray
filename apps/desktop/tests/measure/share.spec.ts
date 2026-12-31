import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { type Desk, press, test, title } from '../app/desk';
import { expect, type Quintray } from '../app/quintray';
import { drop } from '../app/windows';
import { longest, memoryOf, pause, slower, work } from './clock';

test.use({ settings: { welcomed: true } });

const room = (app: Quintray) =>
  app.page.getByRole('navigation').getByRole('button', { name: 'Share' }).click();
const limit = async (app: Quintray, text: string) => {
  await app.page.getByLabel('At most').fill(text);
  await app.page.getByLabel('At most').blur();
};

/** A project with many small files, as after a year of work. */
function project(desk: Desk, name: string, count: number): string {
  const folder = desk.path(name);
  for (let i = 0; i < count; i++) {
    const inside = path.join(folder, `part ${Math.floor(i / 100)}`);
    if (i % 100 === 0) mkdirSync(inside, { recursive: true });
    writeFileSync(path.join(inside, `file ${i}.txt`), `Line ${i} of a small file.\n`.repeat(40));
  }
  return folder;
}

test('how long it takes to make something fit', async ({ desk, app }) => {
  await room(app);
  for (const [what, file, most] of [
    ['a photo with 12 megapixels', desk.photo('night.jpg'), '1 mb'],
    ['a video of a minute in 720p', desk.video('lecture.mp4', 60), '10 mb'],
  ] as const) {
    drop(app, file);
    await limit(app, most);
    await app.houseAtRest();
    const seconds = await work(app, 'Ready to send');
    console.log(`  ${what} under ${most}: ${seconds.toFixed(1)} s`);
    await press(app, 'Send something else');
  }
});

test('the house costs sending one second at most', async ({ desk, app }) => {
  await room(app);
  const photo = desk.photo('night.jpg');
  const seconds = await slower(app, 'Ready to send', async () => {
    drop(app, photo);
    await limit(app, '1 mb');
    return () => press(app, 'Send something else');
  });
  expect(seconds).toBeLessThanOrEqual(1);
});

test('a project with 5,000 files', async ({ desk, app }) => {
  await room(app);
  const folder = project(desk, 'Project', 5000);
  await longest(app);
  const dropped = Date.now();
  drop(app, folder);
  await expect(title(app)).toHaveText('Pack your assignment');
  await expect(app.page.locator('.panel .main')).toContainText('5,000 files');
  console.log(`  looked through after ${Date.now() - dropped} ms`);
  await app.page.getByLabel('Your id').fill('2211043');
  await app.page.getByLabel('Course').fill('CSE321');
  await app.page.getByLabel('Task').fill('Lab3');
  const looking = await longest(app);
  await pause(300);
  const seconds = await work(app, 'Ready to hand in');
  const packing = await longest(app);
  console.log(`  packed, unpacked and compared in ${seconds.toFixed(1)} s`);
  console.log(
    `  longest task ${looking.toFixed(0)} ms and ${packing.toFixed(0)} ms, ${memoryOf(app).toFixed(0)} MB`,
  );
  expect(Math.max(looking, packing)).toBeLessThan(100);
});

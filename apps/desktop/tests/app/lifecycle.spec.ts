import { spawnSync } from 'node:child_process';
import { existsSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { type Desk, press, row, test, title } from './desk';
import { family } from './processes';
import { expect, PROGRAM, Quintray } from './quintray';
import { closeWindow, drop, isMinimised, minimise } from './windows';

test.use({ settings: { welcomed: true } });

/** A job that takes longer than any of these tests. */
async function startLongJob(app: Quintray, desk: Desk): Promise<void> {
  drop(app, desk.video('long.mp4', 300));
  await app.page.getByRole('combobox', { name: 'Convert long.mp4 to' }).selectOption('webm');
  await press(app, 'Convert it');
  await expect(row(app, 'long.mp4')).toContainText(/, [1-9]\d?%/, { timeout: 20_000 });
  expect(desk.made()).toEqual(['long.webm.partial']);
}

const engines = (app: Quintray) => family(app.id).filter(({ name }) => name === 'ffmpeg.exe');
const isThere = (id: number) =>
  spawnSync('tasklist', ['/FI', `PID eq ${id}`, '/NH'], { encoding: 'utf8' }).stdout.includes(
    String(id),
  );

test('closing during a job asks first, and leaves nothing behind', async ({ desk, app }) => {
  const { page } = app;
  await startLongJob(app, desk);
  const engine = engines(app)[0]?.id ?? 0;
  expect(isThere(engine)).toBe(true);

  closeWindow(app);
  const question = page.getByRole('dialog');
  await expect(question).toContainText('1 file is still converting. Stop it?');
  await page.screenshot({ path: 'test-results/real/closing.png' });
  await question.getByRole('button', { name: 'Keep converting' }).click();
  await expect(question).toBeHidden();
  await expect(row(app, 'long.mp4')).toContainText('Converting to WebM');

  closeWindow(app);
  await question.getByRole('button', { name: 'Stop and close' }).click();
  expect(await app.ended()).toBe(0);
  expect(isThere(engine)).toBe(false);
  expect(desk.made()).toEqual([]);
  expect(readdirSync(path.join(app.data, 'sessions'))).toEqual([]);

  const next = await Quintray.open({ data: app.data });
  await press(next, 'History');
  await expect(row(next, 'long.mp4')).toContainText('Stopped');
  await next.close();
});

test('a window that does not answer can still be closed', async ({ desk, app }) => {
  await startLongJob(app, desk);
  // The page is stuck, so nobody shows the question.
  const stuck = app.page.evaluate(() => {
    for (;;);
  });
  stuck.catch(() => {});
  closeWindow(app);
  await new Promise((later) => setTimeout(later, 1500));
  closeWindow(app);
  expect(await app.ended()).toBe(0);
  expect(desk.made()).toEqual([]);
});

test('the question is seen when a minimised window is closed from the taskbar', async ({
  desk,
  app,
}) => {
  await startLongJob(app, desk);
  minimise(app);
  await expect.poll(() => isMinimised(app)).toBe(true);
  closeWindow(app);
  await expect.poll(() => isMinimised(app)).toBe(false);
  await app.page.getByRole('button', { name: 'Stop and close' }).click();
  expect(await app.ended()).toBe(0);
});

test('without a job it closes at once', async ({ app }) => {
  const from = Date.now();
  closeWindow(app);
  expect(await app.ended()).toBe(0);
  expect(Date.now() - from).toBeLessThan(3000);
  expect(readdirSync(path.join(app.data, 'sessions'))).toEqual([]);
});

test('a second copy shows the window that is there', async ({ app }) => {
  const env = { ...process.env, QUINTRAY_DATA_DIR: app.data };
  const { status } = spawnSync(PROGRAM, [], { env, timeout: 10_000 });
  expect(status).toBe(0);
  await press(app, 'Settings');
  await expect(title(app)).toHaveText('Settings');
});

test('after a crash the next start cleans up, and the season is as it was', async ({
  desk,
  app,
}) => {
  await press(app, 'Summer');
  await expect.poll(async () => (await app.stats()).air.kind).toBe('seeds');
  await startLongJob(app, desk);
  const engine = engines(app)[0]?.id ?? 0;
  await app.crash();
  await expect.poll(() => isThere(engine)).toBe(false);
  expect(existsSync(desk.path('long.webm.partial'))).toBe(true);

  const next = await Quintray.open({ data: app.data });
  expect(desk.made()).toEqual([]);
  await expect(next.page.getByRole('button', { name: 'Summer' })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await press(next, 'History');
  await expect(row(next, 'long.mp4')).toContainText(
    'Not saved. Quintray was closed before this file was ready.',
  );
  await next.page.screenshot({ path: 'test-results/real/after-crash.png' });
  await next.close();
});

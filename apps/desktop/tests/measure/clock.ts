import { family } from '../app/processes';
import type { Quintray } from '../app/quintray';

export const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));
export const middle = (all: number[]) =>
  all.toSorted((a, b) => a - b)[Math.floor(all.length / 2)] ?? 0;
export const list = (all: number[]) => all.map((n) => n.toFixed(2)).join(', ');
export const memoryOf = (app: Quintray) =>
  family(app.id).reduce((sum, part) => sum + part.memory, 0);

/** The longest time in which the page did not listen, since the last question. */
export async function longest(app: Quintray): Promise<number> {
  await pause(200);
  return app.page.evaluate(() => {
    const all = (Reflect.get(window, 'tasks') as number[] | undefined) ?? [];
    if (!Reflect.has(window, 'tasks')) {
      Reflect.set(window, 'tasks', all);
      new PerformanceObserver((seen) => {
        for (const { duration } of seen.getEntries()) all.push(duration);
      }).observe({ entryTypes: ['longtask'] });
    }
    return Math.max(0, ...all.splice(0));
  });
}

/** Seconds from the click to the end, as the page sees it. */
export const work = (app: Quintray, done: string) =>
  app.page.evaluate(async (done) => {
    const from = performance.now();
    document.querySelector<HTMLButtonElement>('.panel .main')?.click();
    while (document.querySelector('.panel h2')?.textContent !== done) {
      await new Promise((again) => setTimeout(again, 10));
    }
    return (performance.now() - from) / 1000;
  }, done);

/**
 * How many seconds the scene costs a piece of work. The same work is done with the scene and with
 * reduced motion, in turns, so that both meet the same PC. `ready` brings the files in and returns
 * what makes the panel empty again.
 */
export async function slower(
  app: Quintray,
  done: string,
  ready: (round: number) => Promise<() => Promise<void>>,
): Promise<number> {
  const times: Record<'moving' | 'still', number[]> = { moving: [], still: [] };
  // The first one warms the disk up and is not counted.
  const modes = ['still', 'moving', 'still', 'still', 'moving', 'moving', 'still'] as const;
  for (const [round, mode] of modes.entries()) {
    await app.page.emulateMedia({ reducedMotion: mode === 'still' ? 'reduce' : 'no-preference' });
    const empty = await ready(round);
    await app.houseAtRest();
    times[mode].push(await work(app, done));
    await empty();
  }
  times.still.shift();
  const seconds = middle(times.moving) - middle(times.still);
  console.log(`  with the scene ${list(times.moving)} s, without ${list(times.still)} s`);
  console.log(`  ${seconds.toFixed(2)} s slower with the scene`);
  return seconds;
}

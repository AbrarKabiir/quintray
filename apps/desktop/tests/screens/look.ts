import { test as base, expect, type Page } from '@playwright/test';

/** The sizes in SPEC section 6. */
export const SIZES = {
  small: { width: 1000, height: 640 },
  usual: { width: 1440, height: 860 },
  large: { width: 1920, height: 1080 },
} as const;

/** Opens the page with everything at rest, so that two pictures of it are equal. No error is let pass. */
export const test = base.extend<{ still: undefined }>({
  still: [
    async ({ page }, use) => {
      await page.emulateMedia({ reducedMotion: 'reduce' });
      // Always the same evening.
      await page.clock.setFixedTime(new Date('2026-12-29T19:30:00'));
      const wrong: string[] = [];
      page.on('pageerror', (error) => wrong.push(String(error)));
      page.on(
        'console',
        (message) =>
          message.type() === 'error' && wrong.push(`${message.text()} ${message.location().url}`),
      );
      await use(undefined);
      expect(wrong, 'errors in the console').toEqual([]);
    },
    { auto: true },
  ],
});

/** Opens the page and waits until it listens. `query` is explained in `src/core/stand-in.ts`. */
export async function open(page: Page, query = ''): Promise<void> {
  await page.goto(`/?by-hand${query && `&${query}`}`);
  await expect(page.locator('.panel')).toBeVisible();
}

/** Waits for fonts, sky and house, and compares the window with the picture kept in the repository. */
export async function look(page: Page, name: string): Promise<void> {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForFunction(
    () => {
      const house = Reflect.get(window, 'quintray')?.house;
      const skies = [...document.querySelectorAll<HTMLImageElement>('.skies img')];
      const drawn = house?.frames ?? 0;
      const before = Reflect.get(window, 'framesBefore');
      Reflect.set(window, 'framesBefore', drawn);
      const rests = house && !house.asked && !house.moving && drawn > 0 && drawn === before;
      // With very large text there is no house. Without 3D there is a picture.
      const pictures = [...document.querySelectorAll<HTMLImageElement>('.house-still img')];
      const oneColumn = window.matchMedia('(max-width: 859px)').matches;
      const noHouse = oneColumn || (pictures.length === 1 && pictures[0]?.complete);
      const [sky] = skies;
      const isThere = sky?.complete && getComputedStyle(sky).opacity === '1';
      return (rests || noHouse) && skies.length === 1 && isThere;
    },
    null,
    { polling: 250 },
  );
  // JPEG, because the painted skies make a PNG ten times as large.
  const picture = await page.screenshot({ type: 'jpeg', quality: 72, animations: 'disabled' });
  expect(picture).toMatchSnapshot(`${name}.jpg`, { threshold: 0.2, maxDiffPixels: 100 });
}

export { expect };

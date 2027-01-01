import type { Page } from '@playwright/test';
import { TOOLS } from '../../src/scene/seasons';
import { TOOL_NAMES } from '../../src/words';
import { contrasts } from './contrast';
import { expect, look, open, SIZES, test } from './look';

const go = (page: Page, tool: string) =>
  page.getByRole('navigation', { name: 'Tools' }).getByRole('button', { name: tool }).click();

test.describe('contrast', () => {
  // The last one is the usual window with text at 200%.
  const windows = [
    { width: 960, height: 640 },
    ...Object.values(SIZES),
    { width: 720, height: 430 },
  ];
  for (const season of ['winter', 'summer']) {
    for (const tool of TOOLS) {
      test(`every word on the scene can be read in ${tool}, ${season}`, async ({ page }) => {
        await open(page, `season=${season}`);
        await go(page, TOOL_NAMES[tool]);
        for (const size of windows) {
          await page.setViewportSize(size);
          await rested(page);
          for (const { text, low } of await contrasts(page)) {
            const where = `"${text}" at ${size.width} x ${size.height}`;
            expect.soft(low, where).toBeGreaterThanOrEqual(4.5);
          }
        }
      });
    }
  }
});

/** Text at 200% leaves half the window in each direction. */
const DOUBLED = {
  small: { width: 480, height: 320 },
  usual: { width: 720, height: 430 },
  large: { width: 960, height: 540 },
} as const;

/** Every screen, and how to get there. */
const SCREENS: Record<string, (page: Page) => Promise<void>> = {
  empty: (page) => open(page),
  files: async (page) => {
    await open(page);
    await page.evaluate(() => window.standIn.drop('IMG_2041.heic', 'lecture.mkv'));
    await expect(page.locator('.rows li')).toHaveCount(2);
  },
  failed: async (page) => {
    await SCREENS.files?.(page);
    await page.locator('.main').click();
    await page.evaluate(() => {
      const { say } = window.standIn;
      const path = 'C:\\Users\\Sam\\Pictures\\IMG_2041.jpg';
      say('IMG_2041.heic', { is: 'done', path, proof: 'Checked.', notes: [] });
      const reason = 'Only 12 s of 6 min 4 s would play.';
      say('lecture.mkv', { is: 'failed', reason, next: 'again', log: 'moov atom not found' });
    });
    await expect(page.locator('.rows .failed')).toBeVisible();
  },
  papers: async (page) => {
    await open(page);
    await page.evaluate(() => window.standIn.dropPapers('cover.pdf', 'lab-report.pdf'));
    await expect(page.locator('.offers')).toBeVisible();
  },
  'a scan': async (page) => {
    await open(page);
    await page.evaluate(() => window.standIn.dropPapers('scan-03.pdf'));
    await expect(page.locator('.options')).toBeVisible();
  },
  'a PDF to cut': async (page) => {
    await open(page);
    await page.evaluate(() => window.standIn.dropPapers('lab-report.pdf'));
    await page.getByRole('radio', { name: 'Split' }).click();
  },
  'the pages of a PDF': async (page) => {
    await open(page);
    await page.evaluate(() => window.standIn.dropPapers('lab-report.pdf'));
    await page.getByRole('radio', { name: 'Pages' }).click();
    await expect(page.locator('.prints img').first()).toBeVisible();
  },
  'a question about Word': async (page) => {
    await open(page);
    await page.evaluate(() => window.standIn.dropPapers('lab-report.pdf'));
    await page.getByRole('button', { name: 'Turn it into Word' }).click();
  },
  'a report': async (page) => {
    await SCREENS['a question about Word']?.(page);
    await page.getByRole('button', { name: 'Yes, use it' }).click();
    await page.evaluate(() => window.standIn.finish());
    await expect(page.locator('.report')).toBeVisible();
  },
  'a page to check': async (page) => {
    await SCREENS['a report']?.(page);
    await page.locator('.main').click();
    await expect(page.locator('.proof-page img')).toBeVisible();
  },
  'the text of a scan': async (page) => {
    await SCREENS['a scan']?.(page);
    await page.locator('.main').click();
    await page.evaluate(() => window.standIn.finish());
    await expect(page.locator('.reading')).toBeVisible();
  },
  sending: async (page) => {
    await open(page);
    await go(page, 'Share');
    await page.evaluate(() => window.standIn.dropPapers('final-report.pdf', 'beach.jpg'));
    await expect(page.locator('.places')).toBeVisible();
  },
  'what cannot get that small': async (page) => {
    await open(page);
    await go(page, 'Share');
    await page.evaluate(() => window.standIn.dropPapers('final-report.pdf'));
    await page.locator('.main').click();
    await page.evaluate(() =>
      window.standIn.say('final-report.pdf', {
        ...{ is: 'failed', next: 'smallest', smallest: 12_400_000, log: '' },
        reason: 'It cannot get that small. The smallest Quintray can make is 12.4 MB.',
      }),
    );
    await expect(page.locator('.weight')).toBeVisible();
  },
  'an assignment': async (page) => {
    await open(page, 'id=2211043');
    await go(page, 'Share');
    await page.evaluate(() => window.standIn.dropPapers('Lab3'));
    await expect(page.locator('.rows.left')).toBeVisible();
    // The limits come a moment later, and they are a part of the field's name.
    await expect(page.getByLabel('At most').locator('option').nth(1)).toBeAttached();
  },
  'limits and names': async (page) => {
    await open(page);
    await page.keyboard.press('Control+k');
    await page.keyboard.type('limits');
    await page.keyboard.press('Enter');
    await expect(page.locator('.takes')).toBeVisible();
    await page.getByLabel('Limit of WhatsApp').fill('a lot');
    await page.getByLabel('Limit of WhatsApp').press('Enter');
    await expect(page.locator('.panel [role=alert]')).toBeVisible();
  },
  'a card with its answer': async (page) => {
    await open(page);
    await go(page, 'Study');
    await page.getByLabel('Your answer').fill('10.0.0.1');
    await page.keyboard.press('Enter');
  },
  'all cards': async (page) => {
    await open(page);
    await go(page, 'Study');
    await page.getByRole('radio', { name: 'Cards' }).click();
  },
  'a card on paper': async (page) => {
    await open(page);
    await go(page, 'Study');
    await page.getByRole('radio', { name: 'Cards' }).click();
    await page.getByRole('button', { name: 'Make a card' }).click();
  },
  practice: async (page) => {
    await open(page);
    await go(page, 'Study');
    await page.getByRole('radio', { name: 'Practise' }).click();
    await page.getByRole('button', { name: 'Show me how' }).click();
  },
  deadlines: async (page) => {
    await open(page);
    await go(page, 'Study');
    await page.getByRole('radio', { name: 'Deadlines' }).click();
  },
  settings: async (page) => {
    await open(page, 'sound');
    await page.getByRole('button', { name: 'Settings' }).click();
  },
  history: async (page) => {
    await open(page);
    await page.getByRole('button', { name: 'History' }).click();
    await expect(page.locator('.rows li').first()).toBeVisible();
  },
  'first run': (page) => open(page, 'first-run'),
  'missing engine': async (page) => {
    await open(page, 'first-run&missing=ffmpeg');
    await page.getByRole('button', { name: 'What to do' }).click();
  },
};

test.describe('text at 200%', () => {
  for (const [name, size] of Object.entries(DOUBLED)) {
    for (const [screen, show] of Object.entries(SCREENS)) {
      test(`nothing is cut off or out of reach in the ${name} window: ${screen}`, async ({
        page,
      }) => {
        await page.setViewportSize(size);
        await show(page);
        const wide = await page.evaluate(() => document.documentElement.scrollWidth);
        expect.soft(wide, `${screen} is not wider than the window`).toBeLessThanOrEqual(size.width);
        for (const what of ['.name', '.pill', '.seasons', '.links', '.menu', '.panel', 'h2']) {
          for (const part of await page.locator(what).all()) {
            await part.scrollIntoViewIfNeeded();
            const box = await part.boundingBox();
            const where = `${screen}: ${what}`;
            expect.soft(box?.x, where).toBeGreaterThanOrEqual(0);
            expect.soft((box?.x ?? 0) + (box?.width ?? 0), where).toBeLessThanOrEqual(size.width);
          }
        }
        // What the screen says and what it offers can be seen without scrolling.
        await page.evaluate(() => window.scrollTo(0, 0));
        await expect.soft(page.locator('.main'), `${screen}: button`).toBeInViewport({ ratio: 1 });
        await expect.soft(page.locator('h2'), `${screen}: title`).toBeInViewport({ ratio: 1 });
      });
    }

    test(`the ${name} window looks as it did`, async ({ page }) => {
      await page.setViewportSize(size);
      await SCREENS.files?.(page);
      await look(page, `double-${name}`);
    });
  }

  test('the small summer window looks as it did', async ({ page }) => {
    await page.setViewportSize(DOUBLED.usual);
    await open(page, 'season=summer');
    await look(page, 'double-summer');
  });

  test('the chosen line of the Ctrl K box stays in view', async ({ page }) => {
    await page.setViewportSize(DOUBLED.small);
    await open(page);
    await page.keyboard.press('Control+k');
    for (let i = 0; i < 6; i++) {
      const chosen = page.locator('.option[aria-selected=true]');
      await expect(chosen).toBeInViewport({ ratio: 1 });
      await expect(page.locator('.palette input')).toBeInViewport({ ratio: 1 });
      await page.keyboard.press('ArrowDown');
    }
    await look(page, 'double-palette');
  });
});

test.describe('the keyboard', () => {
  test.setTimeout(60_000);
  const windows = { usual: SIZES.usual, 'smallest at 200%': DOUBLED.small };
  for (const [window, size] of Object.entries(windows)) {
    for (const [screen, show] of Object.entries(SCREENS)) {
      test(`Tab reaches everything: ${screen}, ${window}`, async ({ page }) => {
        await page.setViewportSize(size);
        await show(page);
        await startAtTheTop(page);
        const wanted = await controls(page);
        const seen: Stop[] = [];
        for (let i = 0; i <= wanted.length; i++) {
          await page.keyboard.press('Tab');
          const stop = await focused(page);
          if (!stop) break;
          seen.push(stop);
        }
        expect(seen.map((stop) => stop.name)).toEqual(wanted);
        for (const stop of seen) {
          expect.soft(stop.name, 'it has a name').not.toBe('');
          expect.soft(stop.ring, `ring of ${stop.name}`).toBeGreaterThanOrEqual(2);
          expect.soft(stop.height, `height of ${stop.name}`).toBeGreaterThanOrEqual(44);
          expect.soft(stop.width, `width of ${stop.name}`).toBeGreaterThanOrEqual(44);
          expect.soft(stop.covered, `${stop.name} is covered by`).toBe('');
        }
      });
    }
  }
});

/** Tab goes on from the last click. This puts it back before the first control. */
const startAtTheTop = (page: Page) =>
  page.evaluate(() => {
    const top = document.createElement('i');
    top.tabIndex = -1;
    document.body.prepend(top);
    top.focus();
    top.remove();
  });

interface Stop {
  name: string;
  ring: number;
  width: number;
  height: number;
  covered: string;
}

/** The name a screen reader says. Enough for the controls this app has. */
const NAME = `(element) => (
  element.getAttribute('aria-label') || element.labels?.[0]?.innerText || element.innerText
).replaceAll(/\\s+/g, ' ').trim()`;

/** Every control on the page from the top to the bottom. A group of choices is one stop. */
const controls = (page: Page) =>
  page.evaluate<
    string[]
  >(`[...document.querySelectorAll('button, select, input, textarea, summary, a, [role=option][tabindex="0"]')]
    .filter((e) => e.checkVisibility() && !(e.type === 'radio' && !e.checked))
    .map(${NAME})`);

const focused = (page: Page) =>
  page.evaluate<Stop | null>(`(() => {
    const element = document.activeElement;
    if (!element || element === document.body) return null;
    const style = getComputedStyle(element);
    // The words beside a round or square mark belong to it, and can be clicked too.
    const isMark = ['radio', 'checkbox'].includes(element.type);
    const target = isMark ? element.closest('label') : element;
    const box = target.getBoundingClientRect();
    const points = [[0.5, 4], [0.5, box.height - 4]];
    const on = points.map(([x, y]) => document.elementFromPoint(box.x + box.width * x, box.y + y));
    const other = on.find((hit) => !target.contains(hit));
    return {
      name: (${NAME})(element),
      ring: style.outlineStyle === 'solid' ? parseFloat(style.outlineWidth) : 0,
      width: box.width,
      height: box.height,
      covered: other === undefined ? '' : (other?.className || other?.tagName || 'the edge'),
    };
  })()`);

test.describe('reduced motion', () => {
  test('is followed at once, also in the middle of a movement', async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    await open(page);
    await page.bringToFront();
    await expect
      .poll(() => page.evaluate(() => Reflect.get(window, 'quintray').air.moving))
      .toBe(true);
    await rested(page);
    await go(page, 'Study');
    await page.waitForTimeout(150);
    expect(await page.evaluate(() => Reflect.get(window, 'quintray').house.moving)).toBe(true);

    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.waitForTimeout(100);
    const now = () =>
      page.evaluate(() => {
        const { house, air } = Reflect.get(window, 'quintray');
        const moving = document.getAnimations().filter((a) => a.playState === 'running').length;
        return { house: house.frames, air: air.frames, moving };
      });
    const before = await now();
    expect(before.moving, 'fades that still run').toBe(0);
    await page.waitForTimeout(500);
    expect(await now()).toEqual(before);
    // It has arrived, it did not stop half way.
    for (const what of ['.tool-name', '.view']) {
      await expect(page.locator(what)).toHaveCSS('opacity', '1');
      const inPlace = page.locator(what).evaluate((element) => {
        return new DOMMatrix(getComputedStyle(element).transform).isIdentity;
      });
      expect(await inPlace, `${what} is where it belongs`).toBe(true);
    }
    await expect(page.locator('.skies img')).toHaveCount(1);
    // The flakes stopped wherever they were, so this picture is without them.
    const noAir = await page.addStyleTag({ content: '.air { visibility: hidden }' });
    await look(page, 'reduced-in-the-middle');
    await noAir.evaluate((tag) => (tag as Element).remove());

    // And everything is still there when motion is allowed again.
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    await page.waitForTimeout(100);
    await expect(page.locator('.tool-name')).toHaveCSS('opacity', '1');
    await expect(page.locator('.view')).toHaveCSS('opacity', '1');
    await expect(page.locator('.skies img')).toHaveCSS('opacity', '1');
  });

  test('ends at once too, and the snow falls again', async ({ page }) => {
    await open(page);
    await page.bringToFront();
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    await expect
      .poll(() => page.evaluate(() => Reflect.get(window, 'quintray').air.moving))
      .toBe(true);
  });
});

test('a contrast theme of Windows keeps everything visible', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce', forcedColors: 'active' });
  await SCREENS.settings?.(page);
  await look(page, 'contrast-theme-settings');
  await page.getByRole('button', { name: 'Back to Convert' }).click();
  await page.evaluate(() => window.standIn.drop('IMG_2041.heic', 'lecture.mkv'));
  await page.locator('.main').click();
  await page.evaluate(() => window.standIn.say('lecture.mkv', { is: 'running', share: 0.43 }));
  await expect(page.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '43');
  await look(page, 'contrast-theme-converting');
  await SCREENS['a scan']?.(page);
  await look(page, 'contrast-theme-papers');
});

test.describe('without 3D', () => {
  const noWebGL = () => {
    const real = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, ...all: unknown[]) {
      return /webgl/.test(String(all[0])) ? null : Reflect.apply(real, this, all);
    } as typeof real;
  };

  for (const season of ['winter', 'summer']) {
    test(`a picture of the house stands in its place in ${season}`, async ({ page }) => {
      await page.addInitScript(noWebGL);
      await open(page, `season=${season}`);
      await go(page, 'Find');
      // The picture of the last room stays until this one is loaded.
      await expect(page.locator(`.house-still img[src*="${season}-find"]`)).toHaveCount(1);
      await expect(page.locator('.house-still img')).toHaveCount(1);
      await expect(page.locator('.house canvas')).toHaveCount(0);
      await look(page, `no-3d-${season}`);
    });
  }

  for (const season of ['winter', 'summer']) {
    test(`the five pictures show the real house in ${season}`, async ({ page }) => {
      await open(page, `season=${season}`);
      const shots = async (still: boolean) => {
        const all: string[] = [];
        for (const tool of TOOLS) {
          await go(page, TOOL_NAMES[tool]);
          if (still) {
            // The picture of the last room stays until this one is loaded.
            const right = page.locator(`.house-still img[src*="${season}-${tool}"]`);
            await expect(right).toHaveCount(1);
          }
          await rested(page);
          all.push((await page.screenshot({ animations: 'disabled' })).toString('base64'));
        }
        return all;
      };
      const house = await shots(false);
      await loseDriver(page);
      await expect(page.locator('.house-still img')).toHaveCount(1);
      const pictures = await shots(true);
      for (const [i, tool] of TOOLS.entries()) {
        const far = await page.evaluate(difference, [house[i] ?? '', pictures[i] ?? ''] as const);
        expect.soft(far, tool).toBeLessThan(4);
      }
    });
  }

  test('a file can still be converted', async ({ page }) => {
    await page.addInitScript(noWebGL);
    await SCREENS.failed?.(page);
    await expect(page.getByRole('button', { name: 'Show IMG_2041.jpg' })).toBeVisible();
  });

  test('the picture comes when the driver stops, and the house comes back', async ({ page }) => {
    await open(page);
    const house = page.locator('.house');
    await expect(house.locator('canvas')).toBeVisible();
    await look(page, 'shell-convert-winter');
    await loseDriver(page);
    await expect(page.locator('.house-still img')).toHaveCount(1);
    await expect(house).toBeHidden();
    // Everything goes on without it.
    await go(page, 'Find');
    await expect(page.getByRole('heading', { level: 2 })).toHaveText('Search everything you saved');
    await go(page, 'Convert');

    await page.evaluate(() => Reflect.get(window, 'restore')());
    await expect(page.locator('.house-still')).toHaveCount(0);
    await look(page, 'shell-convert-winter');
  });
});

/** The driver stops, as after a crash or an update. `restore()` on the page starts it again. */
const loseDriver = (page: Page) =>
  page.evaluate(() => {
    const canvas = document.querySelector<HTMLCanvasElement>('.house canvas');
    const driver = canvas?.getContext('webgl2')?.getExtension('WEBGL_lose_context');
    Reflect.set(window, 'restore', () => driver?.restoreContext());
    driver?.loseContext();
  });

/** How far two pictures are apart: the mean of all pixels, from 0 to 255. Runs on the page. */
async function difference(pngs: readonly [string, string]): Promise<number> {
  const pixels = pngs.map(async (png) => {
    const bytes = Uint8Array.from(atob(png), (c) => c.charCodeAt(0));
    const image = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
    const pen = new OffscreenCanvas(image.width, image.height).getContext('2d');
    pen?.drawImage(image, 0, 0);
    return pen?.getImageData(0, 0, image.width, image.height).data ?? new Uint8ClampedArray();
  });
  const [one = new Uint8ClampedArray(), other = one] = await Promise.all(pixels);
  return one.reduce((sum, value, i) => sum + Math.abs(value - (other[i] ?? 0)), 0) / one.length;
}

/** Waits until sky, house and fonts show what they should. */
async function rested(page: Page) {
  await page.waitForTimeout(150);
  // The house takes 5 s to arrive when motion is on.
  const arrives = { timeout: 15_000 };
  await page.waitForFunction(
    () => {
      const { asked, moving, frames } = Reflect.get(window, 'quintray').house;
      const count = (what: string) => document.querySelectorAll(what).length;
      const house = (frames > 0 && !asked && !moving) || count('.house-still img') === 1;
      return house && count('.skies img') === 1;
    },
    null,
    arrives,
  );
}

import { expect, look, SIZES, test } from './look';

const TOOLS = ['Convert', 'Documents', 'Share', 'Find', 'Study'];

test.beforeEach(async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Convert');
});

for (const season of ['Winter', 'Summer']) {
  for (const tool of TOOLS) {
    test(`${tool} in ${season} looks as it did`, async ({ page }) => {
      await page.getByRole('button', { name: season }).click();
      await page.getByRole('navigation').getByRole('button', { name: tool }).click();
      await expect(page.getByRole('heading', { level: 1 })).toHaveText(tool);
      await look(page, `shell-${tool}-${season}`.toLowerCase());
    });
  }
}

for (const size of ['small', 'large'] as const) {
  test(`the ${size} window looks as it did`, async ({ page }) => {
    await page.setViewportSize(SIZES[size]);
    await look(page, `shell-${size}`);
  });
}

test('the panel stands at the bottom right and nothing covers anything', async ({ page }) => {
  const windows = [
    { width: 960, height: 640 },
    { width: 1366, height: 720 },
    ...Object.values(SIZES),
  ];
  for (const size of windows) {
    await page.setViewportSize(size);
    for (const tool of TOOLS) {
      await page.getByRole('navigation').getByRole('button', { name: tool }).click();
      const box = async (what: string) => {
        const found = await page.locator(what).boundingBox();
        if (!found) throw new Error(`${what} is missing`);
        return { ...found, right: found.x + found.width, bottom: found.y + found.height };
      };
      const [panel, header, menu, name] = await Promise.all(
        ['.panel', '.header', '.menu', '.tool-name'].map(box),
      );
      const where = `${tool} at ${size.width} x ${size.height}`;
      if (!panel || !header || !menu || !name) throw new Error(where);
      expect(panel.width, where).toBe(size.width > 1000 ? 392 : 330);
      expect(size.width - panel.right, where).toBeLessThanOrEqual(28);
      expect(size.height - panel.bottom, where).toBeLessThanOrEqual(24);
      expect(panel.y, where).toBeGreaterThan(header.bottom);
      expect(menu.right, where).toBeLessThan(panel.x);
      expect(menu.height, `the menu has one line, ${where}`).toBeLessThan(60);
      expect(header.height, `the header has one line, ${where}`).toBeLessThan(60);
      expect(name.right, where).toBeLessThan(panel.x);
      // The main button is always in view. In the library it is the field.
      await expect(page.locator('.panel :is(.main, .ask-for)')).toBeInViewport({ ratio: 1 });
    }
  }
});

test('the greeting stands on one line with the name', async ({ page }) => {
  for (const size of [{ width: 1366, height: 720 }, SIZES.usual, SIZES.large]) {
    await page.setViewportSize(size);
    // An empty box in a line of text stands exactly where the letters stand.
    const line = (what: string) =>
      page.locator(what).evaluate((element) => {
        const box = document.createElement('span');
        box.style.display = 'inline-block';
        element.append(box);
        const { bottom } = box.getBoundingClientRect();
        box.remove();
        return bottom;
      });
    const name = await line('.header .name');
    const greeting = await line('.header .greeting');
    const where = `${size.width} x ${size.height}`;
    expect(Math.abs(name - greeting), `${name} and ${greeting} at ${where}`).toBeLessThan(0.5);
  }
});

test('a season is chosen with the mouse or the keyboard', async ({ page }) => {
  const winter = page.getByRole('button', { name: 'Winter' });
  const summer = page.getByRole('button', { name: 'Summer' });
  await expect(winter).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('.sill .snow')).toHaveCSS('opacity', '1');
  await expect(page.locator('.sill .garland')).toHaveCSS('opacity', '0');
  await summer.click();
  await expect(summer).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('.sill .snow')).toHaveCSS('opacity', '0');
  await expect(page.locator('.sill .garland')).toHaveCSS('opacity', '1');
  await winter.focus();
  await page.keyboard.press('Enter');
  await expect(winter).toHaveAttribute('aria-pressed', 'true');
});

test('arrow keys move through the menu and the ring shows where', async ({ page }) => {
  const menu = page.getByRole('navigation');
  await menu.getByRole('button', { name: 'Convert' }).focus();
  for (const tool of ['Documents', 'Share', 'Find', 'Study', 'Convert']) {
    await page.keyboard.press('ArrowRight');
    const button = menu.getByRole('button', { name: tool });
    await expect(button).toBeFocused();
    await expect(button).toHaveAttribute('aria-current', 'true');
    await expect(button).toHaveCSS('outline-style', 'solid');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(tool);
  }
  await page.keyboard.press('End');
  await expect(menu.getByRole('button', { name: 'Study' })).toBeFocused();
});

test('a change is announced once', async ({ page }) => {
  await page.getByRole('navigation').getByRole('button', { name: 'Find' }).click();
  const live = page.getByRole('status');
  await expect(live).toHaveCount(1);
  await expect(live).toHaveText(await page.locator('.panel h2').innerText());
});

test('the line for screen readers is never replaced, or a change in it would not be read', async ({
  page,
}) => {
  const line = await page.getByRole('status').elementHandle();
  for (const tool of ['Find', 'Study', 'Convert']) {
    await page.getByRole('navigation').getByRole('button', { name: tool }).click();
    await expect(page.locator('.tool-name')).toHaveText(tool);
    const title = await page.locator('.panel h2').innerText();
    // The attic asks something at once, and the question is read with the title.
    const question = tool === 'Study' && (await page.locator('.question').innerText());
    expect(await line?.evaluate((element) => [element.isConnected, element.textContent])).toEqual([
      true,
      question ? `${title}. ${question}` : title,
    ]);
  }
});

test('what is in the panel rises when the tool changes, but not at the start', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await page.reload();
  await expect(page.locator('.view')).toHaveCSS('opacity', '1', { timeout: 100 });
  for (const tool of ['Find', 'Study', 'Convert']) {
    await page.getByRole('navigation').getByRole('button', { name: tool }).click();
    const opacity = await page.locator('.view').evaluate((view) => getComputedStyle(view).opacity);
    expect(Number(opacity), tool).toBeLessThan(0.9);
    await expect(page.locator('.view')).toHaveCSS('opacity', '1');
  }
});

test('both fonts are ours and they are loaded', async ({ page }) => {
  await page.evaluate(() => document.fonts.ready);
  const loaded = await page.evaluate(() =>
    [...document.fonts].filter((f) => f.status === 'loaded').map((f) => f.family),
  );
  expect(loaded.join()).toContain('Shippori Mincho');
  expect(loaded.join()).toContain('Instrument Sans');
  await expect(page.locator('.panel h2')).toHaveCSS('font-family', /Shippori Mincho.*Nirmala UI/);
  await expect(page.locator('body')).toHaveCSS('font-family', /Instrument Sans.*Nirmala UI/);
});

test('the shade under the menu stays below the workshop', async ({ page }) => {
  for (const size of [{ width: 960, height: 640 }, ...Object.values(SIZES)]) {
    await page.setViewportSize(size);
    const top = (await page.locator('.shade').boundingBox())?.y ?? 0;
    // The belt in the workshop is at three quarters of the window's height.
    expect(top / size.height).toBeGreaterThan(0.7);
  }
});

test('a click while the house is being built is not forgotten', async ({ page }) => {
  await page.addInitScript(() => {
    new MutationObserver((_, watcher) => {
      if (!document.querySelector('.house canvas')) return;
      watcher.disconnect();
      const find = [...document.querySelectorAll<HTMLElement>('.menu button')][3];
      find?.click();
    }).observe(document, { childList: true, subtree: true });
  });
  await page.reload();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Find');
  await expect
    .poll(() => page.evaluate(() => Reflect.get(window, 'quintray').house.light))
    .toBe('find in winter');
});

test('nothing is drawn before our fonts are there, so no word jumps', async ({ page }) => {
  let release = () => {};
  const held = new Promise<void>((done) => {
    release = done;
  });
  await page.route('**/*.woff2', async (route) => {
    await held;
    await route.continue();
  });
  await page.goto('/', { waitUntil: 'commit' });
  await page.waitForFunction(() => document.fonts.size > 0);
  await page.waitForTimeout(300);
  await expect(page.locator('.panel')).toHaveCount(0);
  release();
  await expect(page.locator('.panel')).toBeVisible();
});

import { ENDED, row, test, title } from './desk';
import { expect, type Quintray } from './quintray';
import { answerFiles, closeWindow } from './windows';

/** Goes on with Tab until a control with this name has the focus, and looks at each one on the way. */
async function tabTo(app: Quintray, name: string | RegExp): Promise<void> {
  const seen: string[] = [];
  for (let i = 0; i < 40; i++) {
    const now = await focus(app);
    seen.push(now.name);
    if (typeof name === 'string' ? now.name === name : name.test(now.name)) {
      expect(now.ring, `the ring of ${now.name}`).toBeGreaterThanOrEqual(2);
      return;
    }
    await app.page.keyboard.press('Tab');
  }
  throw new Error(`Tab never came to ${name}, only to: ${seen.join(', ')}`);
}

const focus = (app: Quintray) =>
  app.page.evaluate(() => {
    const one = document.activeElement as HTMLElement;
    const label =
      one.getAttribute('aria-label') ?? (one as HTMLInputElement).labels?.[0]?.textContent;
    const text = one === document.body ? 'nothing' : (label ?? one.textContent);
    const { outlineStyle, outlineWidth } = getComputedStyle(one);
    return {
      name: (text ?? '').replace(/\s+/g, ' ').trim(),
      ring: outlineStyle === 'none' ? 0 : Number.parseFloat(outlineWidth),
    };
  });

/** Focus never falls back to the top of the page after a change. */
const keepsFocus = async (app: Quintray, after: string) =>
  expect((await focus(app)).name, after).not.toBe('nothing');

for (const [season, other] of [
  ['winter', 'Summer'],
  ['summer', 'Winter'],
] as const) {
  for (const motion of ['no-preference', 'reduce'] as const) {
    const how = motion === 'reduce' ? ' with reduced motion' : '';
    test.describe(() => {
      test.use({ settings: { season } });
      test(`from the first page to the end by keyboard only, in ${season}${how}`, async ({
        desk,
        app,
      }) => {
        const { page } = app;
        const { keyboard } = page;
        const shot = (what: string) =>
          page.screenshot({ path: `test-results/keyboard/${season}-${motion}-${what}.png` });
        await page.emulateMedia({ reducedMotion: motion });
        const files = [desk.copy('photo.png'), desk.copy('tone.wav')];

        await expect(title(app)).toHaveText('Come in');
        await tabTo(app, 'Bring something in');
        await keyboard.press('Enter');
        await expect(title(app)).toHaveText('Bring something in');
        await keyboard.press('Enter');
        await answerFiles(app, ...files);
        await expect(title(app)).toHaveText('2 files to convert');
        await keepsFocus(app, 'after the files came');

        await tabTo(app, 'Convert photo.png to');
        await keyboard.press('w');
        await expect(page.getByLabel('Convert photo.png to')).toHaveValue('webp');
        await shot('files');
        await tabTo(app, 'Convert all 2');
        await keyboard.press('Enter');
        await expect(title(app)).toHaveText('Both files are ready', { timeout: ENDED });
        await keepsFocus(app, 'after the work');
        expect(desk.made().sort()).toEqual(['photo.webp', 'tone.mp3']);
        await shot('ready');

        await keyboard.press('Control+k');
        await keyboard.type('past');
        await keyboard.press('Enter');
        await expect(title(app)).toHaveText('Past jobs');
        await expect(row(app, 'photo.webp')).toBeVisible();
        await keepsFocus(app, 'after the box with commands');
        await shot('history');
        await keyboard.press('Escape');
        await expect(title(app)).toHaveText('Both files are ready');
        await keepsFocus(app, 'after History');

        await tabTo(app, 'Convert');
        await keyboard.press('ArrowRight');
        await keyboard.press('ArrowRight');
        await keyboard.press('ArrowRight');
        await keyboard.press('Enter');
        await expect(title(app)).toHaveText('Search everything you saved');
        await keepsFocus(app, 'after another room');
        await tabTo(app, other);
        await keyboard.press('Space');
        await expect(page.getByRole('button', { name: other })).toHaveAttribute(
          'aria-pressed',
          'true',
        );
        await shot('other-season');
        await tabTo(app, 'Find');
        await keyboard.press('ArrowLeft');
        await keyboard.press('ArrowLeft');
        await keyboard.press('ArrowLeft');
        await keyboard.press('Enter');
        await expect(title(app)).toHaveText('Both files are ready');
        await keepsFocus(app, 'after the way back');

        await tabTo(app, 'Convert something else');
        await keyboard.press('Enter');
        await expect(title(app)).toHaveText('Bring something in');
        await keepsFocus(app, 'after the list was cleared');
        await keyboard.press('Enter');
        await answerFiles(app, desk.old('old.avi', 60));
        await expect(title(app)).toHaveText('1 file to convert');
        await tabTo(app, 'Convert it');
        await keyboard.press('Enter');
        await expect(row(app, 'old.avi')).toContainText(/%/, { timeout: 20_000 });

        closeWindow(app);
        const question = page.getByRole('dialog');
        await expect(question).toBeVisible();
        await shot('closing');
        await keyboard.press('Enter');
        await expect(question).toBeHidden();
        await keepsFocus(app, 'after the question');
        closeWindow(app);
        await expect(question).toBeVisible();
        await keyboard.press('Tab');
        await keyboard.press('Enter');
        expect(await app.ended()).toBe(0);
        expect(desk.made().sort()).toEqual(['photo.webp', 'tone.mp3']);
      });
    });
  }
}

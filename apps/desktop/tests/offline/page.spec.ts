import { expect, test } from '../app/quintray';
import { NOBODY } from './setup';

test.use({ settings: { welcomed: true } });

test('the page cannot reach anybody, whatever it tries', async ({ app }) => {
  const { page } = app;
  const answers = await page.evaluate(async (nobody) => {
    const nothing = () => 'nothing came';
    const loaded = (tag: 'img' | 'script' | 'iframe') =>
      new Promise((done) => {
        const element = document.createElement(tag);
        element.onload = () => done(tag === 'iframe' ? 'a frame' : 'it came');
        element.onerror = () => done('nothing came');
        element.src = `https://${nobody}/x`;
        document.body.append(element);
        setTimeout(done, 1500, 'nothing came');
      });
    return [
      await fetch(`https://${nobody}/`).then(() => 'it came', nothing),
      await loaded('img'),
      await loaded('script'),
      navigator.sendBeacon(`https://${nobody}/`) ? 'sent' : 'nothing came',
      String(window.open(`https://${nobody}/`)),
    ];
  }, NOBODY);
  expect(answers.filter((answer) => answer === 'it came')).toEqual([]);
  expect(answers.at(-1)).toBe('null');
});

test('the window never shows another page', async ({ app }) => {
  const { page } = app;
  await page.evaluate((nobody) => {
    location.href = `https://${nobody}/`;
  }, NOBODY);
  await new Promise((done) => setTimeout(done, 1500));
  expect(page.url()).toMatch(/^http:\/\/tauri\.localhost/);
  await expect(page.getByRole('button', { name: 'Choose files' })).toBeVisible();
});

test('the engine of the window has its orders, and the tests cannot hide that', async ({ app }) => {
  const orders = app.engineArguments();
  expect(orders).toContain('--remote-debugging-port');
  expect(orders).toContain('--host-resolver-rules');
  expect(orders).toContain('--disable-background-networking');
});

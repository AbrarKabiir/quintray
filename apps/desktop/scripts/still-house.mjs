// Takes the ten pictures of the house that are shown when a PC cannot draw it. `npm run still`
// Run it again when the house changes. A test compares them with the real house.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';
import { createServer } from 'vite';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const engines = process.env.QUINTRAY_ENGINES ?? path.resolve(root, '../../../tools/engines');
const target = path.join(root, 'src/scene/still');

const STRIP = 420; // pixels that belong to the panel
const HEIGHT = 1080;
const WIDTH = 2600; // what is cut out, with the house in the middle. The ground ends inside it
const WINDOW = 3060;

const server = await createServer({ root, server: { port: 1423 } });
await server.listen();
const browser = await chromium.launch({ channel: 'msedge' });
const work = mkdtempSync(path.join(tmpdir(), 'quintray-still-'));
try {
  for (const season of ['winter', 'summer']) {
    const page = await browser.newPage({
      viewport: { width: WINDOW, height: HEIGHT },
      reducedMotion: 'reduce',
    });
    await page.goto(`http://localhost:1423/?by-hand&season=${season}`);
    await page.addStyleTag({
      content: `body { background: none !important }
        .skies, .air, .tool-name, .shade, .header, .dock, .panel { display: none !important }`,
    });
    for (const tool of ['convert', 'documents', 'share', 'find', 'study']) {
      await page.evaluate((name) => {
        for (const button of document.querySelectorAll('.menu button')) {
          if (button.textContent.toLowerCase() === name) button.click();
        }
      }, tool);
      await page.waitForFunction((light) => {
        const { house } = window.quintray;
        return house.light === light && !house.asked && !house.moving;
      }, `${tool} in ${season}`);
      await page.waitForTimeout(300);
      const png = path.join(work, `${season}-${tool}.png`);
      const x = (WINDOW - STRIP - WIDTH) / 2;
      const clip = { x, y: 0, width: WIDTH, height: HEIGHT };
      await page.screenshot({ path: png, omitBackground: true, clip });
      const webp = path.join(target, `${season}-${tool}.webp`);
      const quality = ['-quality', '84', '-define', 'webp:alpha-quality=90'];
      execFileSync(path.join(engines, 'imagemagick/magick.exe'), [png, ...quality, webp]);
      console.log(webp);
    }
    await page.close();
  }
} finally {
  rmSync(work, { recursive: true });
  await browser.close();
  await server.close();
}

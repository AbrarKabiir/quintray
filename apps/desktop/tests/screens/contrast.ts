import type { Page } from '@playwright/test';

export interface Measured {
  text: string;
  /** Against the pixel behind it that is worst. */
  worst: number;
  /** One pixel in a hundred is worse than this. */
  low: number;
}

/**
 * How well each word on the scene can be read: its colour against every pixel of the box around it.
 * Falling snow is taken away first, because it passes. The house is taken away for the
 * tool name, which stands behind it.
 */
export async function contrasts(page: Page): Promise<Measured[]> {
  const picture = async () =>
    (await page.screenshot({ animations: 'disabled' })).toString('base64');
  const style = (content: string) => page.addStyleTag({ content });
  const remove = (tag: Awaited<ReturnType<typeof style>>) =>
    tag.evaluate((element) => (element as Element).remove());

  const noAir = await style('.air { visibility: hidden }');
  const noWords = await style(`.header *, .dock *, .tool-name {
    color: transparent !important; text-decoration-color: transparent !important; }`);
  const front = await picture();
  const noHouse = await style('.house, .house-still { visibility: hidden }');
  const back = await picture();
  for (const tag of [noAir, noWords, noHouse]) await remove(tag);

  return page.evaluate(
    async (shots) => {
      const open = async (png: string) => {
        const bytes = Uint8Array.from(atob(png), (c) => c.charCodeAt(0));
        const image = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
        const pen = new OffscreenCanvas(image.width, image.height).getContext('2d');
        if (!pen) throw new Error('no canvas');
        pen.drawImage(image, 0, 0);
        return { pen, scale: image.width / window.innerWidth };
      };
      const light = (r: number, g: number, b: number) => {
        const part = (v: number) => {
          const s = v / 255;
          return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
        };
        return 0.2126 * part(r) + 0.7152 * part(g) + 0.0722 * part(b);
      };
      const [front, back] = await Promise.all(shots.map(open));
      if (!front || !back) throw new Error('no pictures');
      const found = [];
      const all = '.name, .greeting, .pill, .links button, .menu button, .tool-name';
      for (const element of document.querySelectorAll<HTMLElement>(all)) {
        const style = getComputedStyle(element);
        if (style.visibility === 'hidden' || element.offsetWidth < 2) continue;
        const range = document.createRange();
        range.selectNodeContents(element);
        const box = range.getBoundingClientRect();
        const { pen, scale } = element.matches('.tool-name') ? back : front;
        const area = [box.x, box.y, box.width, box.height].map((v) => Math.round(v * scale));
        const { data } = pen.getImageData(...(area as [number, number, number, number]));
        const [r = 0, g = 0, b = 0] = (style.color.match(/[\d.]+/g) ?? []).map(Number);
        const text = light(r, g, b);
        const ratios = [];
        for (let i = 0; i < data.length; i += 4) {
          const behind = light(data[i] ?? 0, data[i + 1] ?? 0, data[i + 2] ?? 0);
          ratios.push((Math.max(text, behind) + 0.05) / (Math.min(text, behind) + 0.05));
        }
        ratios.sort((a, b) => a - b);
        found.push({
          text: element.textContent,
          worst: ratios[0] ?? 0,
          low: ratios[Math.floor(ratios.length / 100)] ?? 0,
        });
      }
      return found;
    },
    [front, back],
  );
}

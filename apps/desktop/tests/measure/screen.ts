import type { Page } from '@playwright/test';

/** Lets the page believe in a screen of this size. */
export async function screen(page: Page, width: number, height: number) {
  const session = await page.context().newCDPSession(page);
  await session.send('Emulation.setDeviceMetricsOverride', {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await page.waitForTimeout(500);
}

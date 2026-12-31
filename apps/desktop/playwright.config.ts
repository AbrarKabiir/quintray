import { defineConfig } from '@playwright/test';

/** A second copy of the project can be tested at the same time, on another port. */
const PORT = Number(process.env.QUINTRAY_PORT ?? 1421);

/** The page on its own in the installed Edge, with a stand-in for the core. */
export default defineConfig({
  testDir: './tests/screens',
  outputDir: './test-results/screens',
  snapshotPathTemplate: '{testDir}/pictures/{arg}{ext}',
  fullyParallel: true,
  // The house is drawn by the one graphics chip, so more workers only slow each other down.
  workers: 3,
  timeout: 30_000,
  reporter: [['list']],
  use: {
    baseURL: `http://127.0.0.1:${PORT}`,
    browserName: 'chromium',
    channel: 'msedge',
    actionTimeout: 5_000,
    viewport: { width: 1440, height: 860 },
  },
  webServer: {
    command: `npx vite --port ${PORT}`,
    url: `http://127.0.0.1:${PORT}`,
    reuseExistingServer: false,
  },
});

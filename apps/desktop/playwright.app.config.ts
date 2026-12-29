import { defineConfig } from '@playwright/test';

/** The real program in its real window. `npm run test:app` builds it first. */
export default defineConfig({
  testDir: './tests/app',
  outputDir: './test-results/app',
  // Each test opens a window on the screen, so they take turns.
  workers: 1,
  timeout: 60_000,
  reporter: [['list']],
});

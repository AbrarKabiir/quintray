import { defineConfig } from '@playwright/test';

/** Measures the release build on this PC. `npm run measure` builds it first. */
export default defineConfig({
  testDir: './tests/measure',
  outputDir: './test-results/measure',
  workers: 1,
  // Long enough to wait for a moment without a real hand on the mouse.
  timeout: 400_000,
  reporter: [['list']],
});

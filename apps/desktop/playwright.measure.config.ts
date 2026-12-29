import { defineConfig } from '@playwright/test';

/** Measures the release build on this PC. `npm run measure` builds it first. */
export default defineConfig({
  testDir: './tests/measure',
  outputDir: './test-results/measure',
  workers: 1,
  timeout: 150_000,
  reporter: [['list']],
});

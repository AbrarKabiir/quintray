import { defineConfig } from '@playwright/test';

/** The finished installers, as a person gets them. `npm run release` builds them first. */
export default defineConfig({
  testDir: './tests/release',
  outputDir: './test-results/release',
  workers: 1,
  timeout: 180_000,
  reporter: [['list']],
});

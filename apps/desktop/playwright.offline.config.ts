import { defineConfig } from '@playwright/test';

/** Everything that the real program does, while two watchers look for a way out to the network. */
export default defineConfig({
  testDir: './tests',
  testMatch: ['app/*.spec.ts', 'offline/*.spec.ts'],
  outputDir: './test-results/offline',
  globalSetup: './tests/offline/setup.ts',
  // Microsoft Office goes online by itself (ADR 17). `npm run watch-office` looks at it apart.
  ...(process.env.QUINTRAY_WATCH_OFFICE ? { grep: /@office/ } : { grepInvert: /@office/ }),
  workers: 1,
  timeout: 60_000,
  reporter: [['list']],
});

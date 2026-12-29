// Builds the program with its page inside, then drives the real window.
// `npm run test:app -- scene` runs only the matching files. The window appears on your screen.
import { spawnSync } from 'node:child_process';

const run = (script, args) => {
  const { status } = spawnSync(process.execPath, [script, ...args], { stdio: 'inherit' });
  if (status !== 0) process.exit(status ?? 1);
};
if (!process.env.QUINTRAY_SKIP_BUILD) {
  run('node_modules/@tauri-apps/cli/tauri.js', ['build', '--debug', '--no-bundle', '--ci']);
}
run('node_modules/@playwright/test/cli.js', [
  'test',
  '--config',
  'playwright.app.config.ts',
  ...process.argv.slice(2),
]);

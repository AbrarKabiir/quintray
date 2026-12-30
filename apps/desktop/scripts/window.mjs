// Builds the program with its page inside, then drives the real window.
// `npm run test:app -- scene` tests a debug build, `npm run measure -- scene` measures a release.
// `npm run test:offline` does what `test:app` does, and fails if anything wants out to the network.
// `npm run watch-office` does the same for the tests that use Microsoft Office.
// The window appears on your screen while this runs.
import { spawnSync } from 'node:child_process';

const [kind, ...filters] = process.argv.slice(2);
const release = kind === 'measure';
const office = kind === 'office';

const run = (script, args) => {
  const { status } = spawnSync(process.execPath, [script, ...args], {
    stdio: 'inherit',
    env: {
      ...process.env,
      QUINTRAY_PROFILE: release ? 'release' : 'debug',
      ...(office && { QUINTRAY_WATCH_OFFICE: '1' }),
    },
  });
  if (status !== 0) process.exit(status ?? 1);
};

if (!process.env.QUINTRAY_SKIP_BUILD) {
  const mode = release ? [] : ['--debug'];
  // The two small programs that lie beside it. Tauri builds only the one with the window.
  const small = ['--bin', 'quintray-pages', '--bin', 'quintray-office'];
  const { status } = spawnSync(
    'cargo',
    ['build', '--locked', '-p', 'quintray-core', ...small, ...(release ? ['--release'] : [])],
    { stdio: 'inherit' },
  );
  if (status !== 0) process.exit(status ?? 1);
  run('node_modules/@tauri-apps/cli/tauri.js', ['build', '--no-bundle', '--ci', ...mode]);
}
run('node_modules/@playwright/test/cli.js', [
  'test',
  '--config',
  `playwright.${office ? 'offline' : kind}.config.ts`,
  ...filters,
]);

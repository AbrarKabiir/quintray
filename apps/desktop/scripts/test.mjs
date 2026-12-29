// Runs the unit tests (Vitest) and the screen tests (Playwright) at the same time.
// `npm test -- shell rooms` runs only the test files whose name contains one of those words.
import { spawn } from 'node:child_process';
import { globSync, realpathSync } from 'node:fs';

// Windows treats d: and D: as one folder. Vitest does not, and would load itself twice.
process.chdir(realpathSync.native(process.cwd()));

const filters = process.argv.slice(2);
const find = (pattern) => globSync(pattern).map((file) => file.replaceAll('\\', '/'));
const wanted = (file) => filters.length === 0 || filters.some((word) => file.includes(word));

const suites = [
  {
    name: 'units',
    files: find('src/**/*.test.{ts,tsx}').filter(wanted),
    run: ['node_modules/vitest/vitest.mjs', 'run'],
  },
  {
    name: 'screens',
    files: find('tests/screens/**/*.spec.ts').filter(wanted),
    run: ['node_modules/@playwright/test/cli.js', 'test'],
  },
].filter((suite) => suite.files.length > 0);

if (suites.length === 0) {
  console.error(`No test file matches: ${filters.join(' ')}`);
  process.exit(1);
}

const results = await Promise.all(
  suites.map(
    ({ name, files, run }) =>
      new Promise((done) => {
        const child = spawn(process.execPath, [...run, ...files], { stdio: 'pipe' });
        let said = '';
        child.stdout.on('data', (part) => {
          said += part;
        });
        child.stderr.on('data', (part) => {
          said += part;
        });
        child.on('close', (code) => {
          // Printed in one piece, so the two suites do not mix their lines.
          console.log(`\n== ${name} (${files.length} files) ==\n${said.trim()}`);
          done(code === 0);
        });
      }),
  ),
);
process.exit(results.every(Boolean) ? 0 : 1);

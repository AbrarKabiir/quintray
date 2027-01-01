// `npm run release` builds both installers into `target/installers`.
// `npm run release:try` unpacks the small one and tries what is in it. Nothing is installed.
// `npm run release:check` installs each of them, converts files with it and uninstalls it again.
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import path from 'node:path';
import { writeLicences } from './licences.mjs';

const APP = path.resolve(import.meta.dirname, '..');
const ROOT = path.resolve(APP, '../..');
const TARGET = path.join(ROOT, 'target');
const ENGINES = process.env.QUINTRAY_ENGINES ?? path.resolve(ROOT, '../tools/engines');
const RELEASE = path.join(TARGET, 'release');
const LICENCES = path.join(TARGET, 'licences');

const { version } = JSON.parse(readFileSync(path.join(APP, 'src-tauri/tauri.conf.json'), 'utf8'));

function run(program, args, cwd = APP) {
  const { status, error } = spawnSync(program, args, { cwd, stdio: 'inherit' });
  if (error) throw error;
  if (status !== 0) process.exit(status ?? 1);
}
const tauri = (...args) =>
  run(process.execPath, ['node_modules/@tauri-apps/cli/tauri.js', ...args, '--ci']);

/** The command line, and the two that draw PDF pages and speak with Office. */
const PROGRAMS = ['quintray', 'quintray-pages', 'quintray-office'];
/** The engines that come along. LibreOffice does not: Quintray uses it if the PC has it. */
const PARTS = ['ffmpeg', 'imagemagick', 'qpdf', 'pdfium', 'tesseract'];

const resources = {
  ...Object.fromEntries(PROGRAMS.map((it) => [path.join(RELEASE, `${it}.exe`), `${it}.exe`])),
  ...Object.fromEntries(PARTS.map((it) => [`${path.join(ENGINES, it)}/`, `engines/${it}/`])),
  [`${LICENCES}/`]: 'licences/',
};

/** The first one brings WebView2 along, for a PC that is never online. The other one fetches it. */
const INSTALLERS = [
  { name: `Quintray-${version}-setup.exe`, webview: 'offlineInstaller' },
  { name: `Quintray-${version}-setup-online.exe`, webview: 'downloadBootstrapper' },
];

function build(installers) {
  rmSync(LICENCES, { recursive: true, force: true });
  writeLicences(LICENCES, ENGINES);
  const programs = PROGRAMS.flatMap((it) => ['--bin', it]);
  run('cargo', ['build', '--release', '--locked', '--offline', ...programs], ROOT);
  tauri('build', '--no-bundle');
  const folder = path.join(TARGET, 'installers');
  mkdirSync(folder, { recursive: true });
  for (const { name, webview } of installers) {
    const windows = { webviewInstallMode: { type: webview } };
    const config = JSON.stringify({ bundle: { resources, windows } });
    tauri('bundle', '--bundles', 'nsis', '--config', config);
    const made = path.join(RELEASE, 'bundle/nsis', `Quintray_${version}_x64-setup.exe`);
    copyFileSync(made, path.join(folder, name));
    const size = Math.round(statSync(path.join(folder, name)).size / 1e6);
    console.log(`\n${path.join(folder, name)}  ${size} MB\n`);
  }
}

const TESTS = { try: 'unpacked', check: 'installer' };
const tests = TESTS[process.argv[2]];
if (tests) {
  const config = ['--config', 'playwright.release.config.ts'];
  run(process.execPath, ['node_modules/@playwright/test/cli.js', 'test', tests, ...config]);
} else {
  // `npm run release small` builds only the one that `release:try` needs.
  build(process.argv[2] === 'small' ? INSTALLERS.slice(1) : INSTALLERS);
}

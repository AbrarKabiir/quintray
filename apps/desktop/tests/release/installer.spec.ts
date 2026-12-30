import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { test as base, type Desk, ENDED, press, title } from '../app/desk';
import { expect, Quintray } from '../app/quintray';
import { drop } from '../app/windows';
import { imports, isInWindows } from './imports';

const INSTALLERS = path.resolve(import.meta.dirname, '../../../../target/installers');
const { version } = JSON.parse(
  readFileSync(path.resolve(import.meta.dirname, '../../src-tauri/tauri.conf.json'), 'utf8'),
);
const KEYS = [
  String.raw`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Quintray`,
  String.raw`HKCU\Software\Quintray`,
];
const LOCAL = process.env.LOCALAPPDATA ?? '';
/** Windows knows where these are. Many people have their desktop in OneDrive. */
const SHORTCUTS = ['Programs', 'Desktop'].map((folder) => {
  const ask = `[Environment]::GetFolderPath('${folder}')`;
  const said = execFileSync('powershell', ['-NoProfile', '-Command', ask], { encoding: 'utf8' });
  return path.join(said.trim(), 'Quintray.lnk');
});

/** What Windows has written down about it. */
const registered = () => KEYS.filter((key) => spawnSync('reg', ['query', key]).status === 0);

/** Everything in a folder, with paths as in `engines/ffmpeg/ffmpeg.exe`. */
const all = (folder: string): string[] =>
  readdirSync(folder, { recursive: true, encoding: 'utf8' }).map((it) => it.replaceAll('\\', '/'));

/** What a new PC has: no engines from the build, and no folder of a programmer in the PATH. */
const plainPc = (data: string): NodeJS.ProcessEnv => {
  const env: NodeJS.ProcessEnv = { ...process.env, QUINTRAY_DATA_DIR: data };
  delete env.QUINTRAY_ENGINES;
  const windows = process.env.SystemRoot ?? 'C:\\Windows';
  return { ...env, PATH: `${windows}\\System32;${windows}` };
};

/** The shorter installer asks for no folder, so both ways are tried. */
const CASES = [
  { installer: `Quintray-${version}-setup.exe`, where: 'its usual folder' },
  { installer: `Quintray-${version}-setup-online.exe`, where: 'a folder with an odd name' },
] as const;

const test = base.extend<{ empty: string }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright reads the needed fixtures from here
  empty: async ({}, use) => {
    const folder = mkdtempSync(path.join(tmpdir(), 'quintray ü ছবি '));
    await use(folder);
    rmSync(folder, { recursive: true, force: true, maxRetries: 20 });
  },
});

for (const { installer, where } of CASES) {
  test(`${installer} installs into ${where}, works, and leaves nothing`, async ({
    desk,
    empty,
  }) => {
    const usual = where === 'its usual folder';
    const home = usual ? path.join(LOCAL, 'Quintray') : path.join(empty, 'Quintray');
    // A Quintray that a person uses is never touched.
    expect(registered(), 'Quintray is installed on this PC already').toEqual([]);
    expect(existsSync(home), `${home} is there already`).toBe(false);

    const setup = path.join(INSTALLERS, installer);
    // NSIS wants /D as the last argument, without quotes, whatever is in the path.
    const args = usual ? ['/S'] : ['/S', `/D=${home}`];
    try {
      const { status, error } = spawnSync(setup, args, { windowsVerbatimArguments: true });
      expect(error).toBeUndefined();
      expect(status).toBe(0);
      expect(registered()).toEqual(KEYS);
      for (const shortcut of SHORTCUTS) expect(existsSync(shortcut), shortcut).toBe(true);
      hasWhatItNeeds(home);
      convertsOnTheCommandLine(home, desk, path.join(empty, 'data'));
      worksOnDocuments(home, desk, path.join(empty, 'data'));
      await convertsInTheWindow(home, desk);
    } finally {
      const uninstall = path.join(home, 'uninstall.exe');
      if (existsSync(uninstall)) execFileSync(uninstall, ['/S']);
    }
    // It goes on in a copy of itself, because a program cannot delete its own file. The folder
    // goes first and the registry last.
    const left = () => [...registered(), ...[home, ...SHORTCUTS].filter((it) => existsSync(it))];
    await expect.poll(left, { timeout: 30_000 }).toEqual([]);
  });
}

test('version 0.1 becomes this one, and keeps history and settings', async ({ desk, empty }) => {
  const home = path.join(LOCAL, 'Quintray');
  const data = path.join(empty, 'data');
  expect(registered(), 'Quintray is installed on this PC already').toEqual([]);
  expect(existsSync(home), `${home} is there already`).toBe(false);
  const install = (name: string) =>
    expect(spawnSync(path.join(INSTALLERS, name), ['/S']).status, name).toBe(0);
  const run = (...args: string[]) =>
    spawnSync(path.join(home, 'quintray.exe'), args, { env: plainPc(data), encoding: 'utf8' });
  const open = () => Quintray.open({ installed: path.join(home, 'quintray-desktop.exe'), data });
  const season = (app: Quintray, name: string) =>
    expect(app.page.getByRole('button', { name })).toHaveAttribute('aria-pressed', 'true');
  try {
    install('Quintray-0.1.0-setup-online.exe');
    expect(run('--version').stdout).toBe('quintray 0.1.0\n');
    expect(run('convert', desk.copy('photo.heic'), '--to', 'jpg').status).toBe(0);
    const before = await open();
    for (const name of ['Summer', 'Winter', 'Summer']) {
      await press(before, name);
      await season(before, name);
    }
    const settings = path.join(data, 'settings.json');
    await expect.poll(() => readFileSync(settings, 'utf8')).toContain('summer');
    await before.close({ keepData: true });

    install(`Quintray-${version}-setup-online.exe`);
    expect(run('--version').stdout).toBe(`quintray ${version}\n`);
    expect(run('history').stdout).toContain('photo.heic: ');
    hasWhatItNeeds(home);
    const after = await open();
    try {
      await season(after, 'Summer');
      await press(after, 'History');
      await expect(after.page.locator('.panel')).toContainText('photo.jpg');
    } finally {
      await after.close({ keepData: true });
    }
  } finally {
    const uninstall = path.join(home, 'uninstall.exe');
    if (existsSync(uninstall)) execFileSync(uninstall, ['/S']);
  }
  const left = () => [...registered(), ...[home, ...SHORTCUTS].filter((it) => existsSync(it))];
  await expect.poll(left, { timeout: 30_000 }).toEqual([]);
});

function hasWhatItNeeds(home: string): void {
  const files = all(home);
  expect(files).toEqual(
    expect.arrayContaining([
      'quintray-desktop.exe',
      'quintray.exe',
      'quintray-pages.exe',
      'quintray-office.exe',
      'engines/ffmpeg/ffmpeg.exe',
      'engines/ffmpeg/ffprobe.exe',
      'engines/imagemagick/magick.exe',
      'engines/imagemagick/policy.xml',
      'engines/qpdf/qpdf.exe',
      'engines/pdfium/pdfium.dll',
      'engines/tesseract/tesseract.exe',
      'engines/tesseract/tessdata/eng.traineddata',
      'engines/tesseract/tessdata/ben.traineddata',
      'engines/tesseract/tessdata/osd.traineddata',
      'licences/README.txt',
      'licences/Quintray.txt',
      'licences/FFmpeg.txt',
      'licences/ImageMagick.txt',
      'licences/ImageMagick notices.txt',
      'licences/qpdf.txt',
      'licences/PDFium.txt',
      'licences/Tesseract.txt',
      'licences/Fonts.txt',
      'licences/Libraries.txt',
    ]),
  );
  // Nothing of the build is in there.
  expect(files.filter((name) => /\.(pdb|d|lib|map|ts|rs|partial)$/.test(name))).toEqual([]);

  const missing = files
    .filter((name) => /\.(exe|dll)$/i.test(name))
    .flatMap((name) => {
      const beside = readdirSync(path.dirname(path.join(home, name))).map((it) => it.toLowerCase());
      return imports(path.join(home, name))
        .filter((library) => !isInWindows(library) && !beside.includes(library))
        .map((library) => `${name} needs ${library}`);
    });
  expect(missing, 'a new PC does not have these').toEqual([]);

  const libraries = readFileSync(path.join(home, 'licences/Libraries.txt'), 'utf8');
  for (const name of ['tauri 2.', 'rusqlite 0.', 'react 19.', 'three 0.180.0', 'motion 15.']) {
    expect(libraries).toContain(name);
  }
}

function convertsOnTheCommandLine(home: string, desk: Desk, data: string): void {
  const run = (...args: string[]) =>
    spawnSync(path.join(home, 'quintray.exe'), args, { env: plainPc(data), encoding: 'utf8' });
  const picture = run('convert', desk.copy('photo.heic'), '--to', 'jpg');
  expect(picture.stderr).toBe('Your file is ready.\n');
  expect(picture.status).toBe(0);
  const film = run('convert', desk.copy('clip.avi'), '--to', 'mp4');
  expect(film.stderr).toBe('Your file is ready.\n');
  expect(film.status).toBe(0);
  for (const name of ['photo.jpg', 'clip.mp4']) {
    expect(statSync(desk.path(name)).size).toBeGreaterThan(1000);
  }
}

/** Each of these needs another engine, or another of our own programs. */
function worksOnDocuments(home: string, desk: Desk, data: string): void {
  const run = (...args: string[]) => {
    const { status, stderr } = spawnSync(path.join(home, 'quintray.exe'), args, {
      env: plainPc(data),
      encoding: 'utf8',
    });
    expect(status, stderr).toBe(0);
  };
  const [text, scan] = [desk.copy('notes.pdf'), desk.copy('scan.pdf')];
  run('join', text, scan);
  run('pictures', text);
  run('read', scan, '--language', 'eng,ben');
  expect(desk.made().length).toBeGreaterThanOrEqual(3 + 2);
}

async function convertsInTheWindow(home: string, desk: Desk): Promise<void> {
  const app = await Quintray.open({ installed: path.join(home, 'quintray-desktop.exe') });
  try {
    await expect(title(app)).toHaveText('Come in');
    await expect(app.page.locator('.panel')).toContainText('ImageMagick 7.1.2');
    await expect(app.page.locator('.panel')).toContainText('FFmpeg 9.1');
    drop(app, desk.copy('photo.png'), desk.copy('tone.wav'));
    await press(app, 'Convert all 2');
    await expect(title(app)).toHaveText('Both files are ready', { timeout: ENDED });
    await app.page.screenshot({ path: 'test-results/real/installed.png' });
  } finally {
    await app.close();
  }
}

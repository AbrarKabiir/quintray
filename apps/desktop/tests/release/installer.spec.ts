import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { test as base, press } from '../app/desk';
import { expect, Quintray } from '../app/quintray';
import {
  convertsInTheWindow,
  convertsOnTheCommandLine,
  findsWords,
  getsFilesReady,
  hasWhatItNeeds,
  helpsToStudy,
  plainPc,
  worksOnDocuments,
} from './works';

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
      getsFilesReady(home, desk, path.join(empty, 'data'));
      findsWords(home, desk, path.join(empty, 'data'));
      helpsToStudy(home, desk, path.join(empty, 'data'));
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

for (const old of ['0.1.0', '0.2.0']) {
  test(`${old} becomes this one, and keeps history and settings`, async ({ desk, empty }) => {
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
      install(`Quintray-${old}-setup-online.exe`);
      expect(run('--version').stdout).toBe(`quintray ${old}\n`);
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
}

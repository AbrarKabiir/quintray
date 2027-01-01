import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { test } from '../app/desk';
import {
  convertsInTheWindow,
  convertsOnTheCommandLine,
  findsWords,
  getsFilesReady,
  hasWhatItNeeds,
  helpsToStudy,
  worksOnDocuments,
} from './works';

const ROOT = path.resolve(import.meta.dirname, '../../../..');
const TOOLS = path.resolve(
  process.env.QUINTRAY_ENGINES ?? path.join(ROOT, '../tools/engines'),
  '..',
);
/** `scripts/get-engines.ps1` leaves it here. */
const SEVEN_ZIP = path.join(TOOLS, 'downloads/engines/7zip-26.07/7z.exe');
const { version } = JSON.parse(
  readFileSync(path.resolve(import.meta.dirname, '../../src-tauri/tauri.conf.json'), 'utf8'),
);

test('what is in the installer works, without installing it', async ({ desk }) => {
  const folder = mkdtempSync(path.join(tmpdir(), 'quintray ü ছবি '));
  try {
    const home = path.join(folder, 'Quintray');
    const setup = path.join(ROOT, `target/installers/Quintray-${version}-setup-online.exe`);
    execFileSync(SEVEN_ZIP, ['x', setup, `-o${home}`, '-y', '-bso0', '-bsp0']);
    // What the installer itself uses while it runs.
    rmSync(path.join(home, '$PLUGINSDIR'), { recursive: true, force: true });
    hasWhatItNeeds(home);
    convertsOnTheCommandLine(home, desk, path.join(folder, 'data'));
    worksOnDocuments(home, desk, path.join(folder, 'data'));
    getsFilesReady(home, desk, path.join(folder, 'data'));
    findsWords(home, desk, path.join(folder, 'data'));
    helpsToStudy(home, desk, path.join(folder, 'data'));
    await convertsInTheWindow(home, desk);
  } finally {
    rmSync(folder, { recursive: true, force: true, maxRetries: 20 });
  }
});

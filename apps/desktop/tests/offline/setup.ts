import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { mkdtempSync, readdirSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { ENGINES } from '../app/quintray';
import { readNetLog } from './netlog';

/** An address for examples. It belongs to nobody, and nobody answers. */
export const NOBODY = '192.0.2.1';

/** WebView2 does this by itself, now and then, and no order stops it. ADR 11 accepts only this. */
const ACCEPTED =
  /^msedgewebview2\.exe of quintray-desktop\.exe TCP \S+ port 443 for sign-in at substrate\.office\.com$/;

/** Microsoft Office does what it wants, and a person is asked before Quintray uses it (ADR 17). */
const OFFICE = /^(winword|excel|powerpnt)\.exe /;

/** Looks on while all other tests run. What it finds at the end makes the whole run fail. */
export default async function setup(): Promise<() => Promise<void>> {
  const folder = mkdtempSync(path.join(tmpdir(), 'quintray-net-'));
  process.env.QUINTRAY_NET_LOGS = folder;
  const seen = path.join(folder, 'connections.txt');
  const watcher = spawn(
    'powershell',
    [
      ...['-NoProfile', '-ExecutionPolicy', 'Bypass'],
      ...['-File', path.join(import.meta.dirname, 'watch.ps1'), '-Seen', seen],
    ],
    { stdio: ['pipe', 'pipe', 'inherit'] },
  );
  await once(watcher.stdout, 'data');

  return async () => {
    // Proof that the watcher is not blind: an engine that does try to get out.
    const control = ['-v', 'quiet', '-timeout', '700000', '-i', `tcp://${NOBODY}:9`];
    spawnSync(path.join(ENGINES, 'ffmpeg/ffmpeg.exe'), control);
    watcher.stdin.end();
    await once(watcher, 'exit');
    const connections = readFileSync(seen, 'utf8').split(/\r?\n/).filter(Boolean);
    const expected = `ffmpeg.exe TCP ${NOBODY} port 9`;
    if (!connections.includes(expected)) throw new Error('the watcher saw nothing at all');

    const logs = readdirSync(folder)
      .filter((name) => name.endsWith('.json'))
      .map((name) => readNetLog(path.join(folder, name)));
    if (logs.length === 0) throw new Error('no window wrote a log');
    const blind = logs.filter(({ inside }) => !inside.some((to) => to.includes('ipc.localhost')));
    if (blind.length > 0) throw new Error(`${blind.length} logs do not show the page itself`);

    const office = connections.filter((line) => OFFICE.test(line));
    const accepted = connections.filter((line) => ACCEPTED.test(line));
    const outside = new Set([
      ...connections.filter(
        (line) => line !== expected && !accepted.includes(line) && !office.includes(line),
      ),
      ...logs.flatMap((log) => log.outside),
    ]);
    console.log(`\n  ${logs.length} windows were watched, ${outside.size} ways out were tried`);
    console.log(`  WebView2's own sign-in connected ${accepted.length} times`);
    console.log(`  Microsoft Office connected by itself ${office.length} times`);
    if (outside.size > 0) throw new Error(`Quintray wanted out:\n  ${[...outside].join('\n  ')}`);
  };
}

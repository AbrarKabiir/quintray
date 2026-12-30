import { type ChildProcess, execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import path from 'node:path';
import type { Quintray } from './quintray';

const SCRIPT = path.join(import.meta.dirname, 'windows.ps1');

const command = (order: object) => [
  ...['-NoProfile', '-STA', '-ExecutionPolicy', 'Bypass', '-File', SCRIPT],
  ...['-Encoded', Buffer.from(JSON.stringify(order)).toString('base64')],
];

const run = (order: object): string[] =>
  execFileSync('powershell', command(order), { encoding: 'utf8', timeout: 60_000 })
    .split(/\r?\n/)
    .filter(Boolean);

/** Drags files over the window and lets go, as from Explorer. The window comes to the pointer. */
export function drop(app: Quintray, ...paths: string[]): void {
  run({ do: 'drop', id: app.id, paths });
}

/** Windows' own dialogs. The numbers are the names of their parts in every language. */
const FILES = { field: '1148', button: '1' };
const FOLDER = { field: '1152', button: '1' };

/** Types into the dialog that is open now, or will be in a moment. Gives back its title. */
export const answerFiles = async (app: Quintray, ...paths: string[]) =>
  run({ do: 'answer', id: app.id, ...FILES, text: paths.map((p) => `"${p}"`).join(' ') })[0];

export const answerFolder = async (app: Quintray, folder: string) =>
  run({ do: 'answer', id: app.id, ...FOLDER, text: folder })[0];

/** Has something on the clipboard while `use` runs. What you had copied comes back after it. */
export async function whileCopied(
  what: { paths: string[] } | { picture: string } | { text: string; hangs?: boolean },
  use: () => Promise<void>,
): Promise<void> {
  const holder: ChildProcess = spawn('powershell', command({ do: 'copy', ...what }), {
    stdio: ['pipe', 'pipe', 'inherit'],
  });
  const gone = once(holder, 'exit');
  if (!holder.stdout || !holder.stdin) throw new Error('no way to talk to the holder');
  await Promise.race([
    once(holder.stdout, 'data'),
    gone.then(() => Promise.reject(new Error('nothing was copied'))),
  ]);
  try {
    await use();
  } finally {
    holder.stdin.end('\n');
    await gone;
  }
}

/** The words that are on the clipboard now. Only for use inside `whileCopied`. */
export const copiedText = (): string => run({ do: 'copied' }).join('\n');

/** The cross at the top right. */
export const closeWindow = (app: Quintray) => void run({ do: 'close', id: app.id });

/** In front of everything, with the focus of the keyboard. Yours goes to it for a moment. */
export const bringToFront = (app: Quintray) => void run({ do: 'front', id: app.id });

/** The small line at the top right. */
export const minimise = (app: Quintray) => void run({ do: 'minimise', id: app.id });

/** The button in the taskbar. */
export const restore = (app: Quintray) => void run({ do: 'restore', id: app.id });
export const isMinimised = (app: Quintray) => run({ do: 'look', id: app.id })[0] === 'True';

/** Closes all dialogs of Windows that this program has open. Gives back how many there were. */
export const dismissDialogs = (app: Quintray): number =>
  Number(run({ do: 'dismiss', id: app.id })[0]);

/** Waits for a plain message of Windows from this program, reads it and presses OK. */
export function readMessage(id: number): { title: string; text: string } {
  const [title = '', ...text] = run({ do: 'message', id });
  return { title, text: text.join(' ') };
}

/** The files that Explorer has marked in this folder. Closes that Explorer window again. */
export const markedInExplorer = (folder: string): string[] => run({ do: 'explorer', folder });

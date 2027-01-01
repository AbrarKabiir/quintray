import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import type { Locator } from '@playwright/test';
import { test as base, ENGINES, expect, type Quintray } from './quintray';

export const FIXTURES = path.resolve(import.meta.dirname, '../../../../tests/fixtures');
const MADE = path.resolve(import.meta.dirname, '../../../../target/made-for-tests');
/** Long enough for every conversion in these tests. */
export const ENDED = 40_000;

/** A folder with a person's files in it. Nothing in there may ever change. */
export class Desk {
  readonly folder = mkdtempSync(path.join(tmpdir(), 'quintray-desk-'));
  private readonly before = new Map<string, string>();
  private readonly folders = new Set<string>();

  path = (name: string) => path.join(this.folder, name);

  private keep(name: string): string {
    this.before.set(name, hash(this.path(name)));
    return this.path(name);
  }

  copy(fixture: string, name = fixture): string {
    copyFileSync(path.join(FIXTURES, fixture), this.path(name));
    return this.keep(name);
  }

  write(name: string, text: string): string {
    writeFileSync(this.path(name), text);
    return this.keep(name);
  }

  /** The first half of a file, as after a broken download. */
  cut(fixture: string, name: string): string {
    const whole = readFileSync(path.join(FIXTURES, fixture));
    writeFileSync(this.path(name), whole.subarray(0, whole.length / 2));
    return this.keep(name);
  }

  video = (name: string, seconds: number) =>
    this.make(name, `s=1280x720:r=30:d=${seconds}`, ['-preset', 'ultrafast']);

  /** As old cameras made them, but in Full HD. The pictures have to be packed again. */
  old = (name: string, seconds: number) =>
    this.make(name, `s=1920x1080:r=30:d=${seconds}`, ['-c:v', 'mpeg4', '-q:v', '4']);

  /** Made once and kept in `target`, because it takes longer than most tests. */
  private make(name: string, size: string, pack: string[]): string {
    const kept = path.join(MADE, `${size.replace(/\W/g, '-')}-${name}`);
    if (!existsSync(kept)) {
      mkdirSync(MADE, { recursive: true });
      const half = path.join(MADE, `half-${name}`);
      execFileSync(path.join(ENGINES, 'ffmpeg/ffmpeg.exe'), [
        ...['-v', 'error', '-y', '-f', 'lavfi', '-i', `testsrc2=${size}`],
        ...[...pack, '-pix_fmt', 'yuv420p', half],
      ]);
      renameSync(half, kept);
    }
    copyFileSync(kept, this.path(name));
    return this.keep(name);
  }

  /** Twelve million noisy points, as from a phone at night. It has a place and a camera in it. */
  photo(name: string): string {
    const kept = path.join(MADE, 'night.jpg');
    if (!existsSync(kept)) {
      mkdirSync(MADE, { recursive: true });
      const half = path.join(MADE, 'half-night.jpg');
      execFileSync(path.join(ENGINES, 'imagemagick/magick.exe'), [
        path.join(FIXTURES, 'photo.jpg'),
        ...['-resize', '4000x3000!', '-seed', '7', '-attenuate', '0.4', '+noise', 'Gaussian'],
        ...['-quality', '95', half],
      ]);
      renameSync(half, kept);
    }
    copyFileSync(kept, this.path(name));
    return this.keep(name);
  }

  /** A folder with these files in it. */
  project(name: string, files: Record<string, string>): string {
    for (const [file, text] of Object.entries(files)) {
      mkdirSync(path.dirname(this.path(`${name}/${file}`)), { recursive: true });
      this.write(`${name}/${file}`, text);
    }
    this.folders.add(name);
    return this.path(name);
  }

  /** The person deletes a file. */
  bin(name: string): void {
    rmSync(this.path(name));
    this.before.delete(name);
  }

  /** What is there besides the files the person had. */
  made = () =>
    readdirSync(this.folder).filter((name) => !this.before.has(name) && !this.folders.has(name));

  check(): void {
    for (const [name, was] of this.before) expect(hash(this.path(name)), name).toBe(was);
  }
}

const hash = (file: string) => createHash('sha256').update(readFileSync(file)).digest('hex');

export const test = base.extend<{ desk: Desk }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright reads the needed fixtures from here
  desk: async ({}, use) => {
    const desk = new Desk();
    await use(desk);
    desk.check();
    rmSync(desk.folder, { recursive: true });
  },
});

export const row = (app: Quintray, name: string): Locator =>
  app.page.locator('.rows li').filter({ hasText: name });
export const press = (app: Quintray, name: string | RegExp) =>
  app.page.getByRole('button', { name }).click();
export const title = (app: Quintray) => app.page.locator('.panel h1, .panel h2').first();

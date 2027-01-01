import { type ChildProcess, execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { type Browser, test as base, chromium, type Page } from '@playwright/test';
import type { Settings } from '../../src/core/core';
import type { stats } from '../../src/stats';

export const PROGRAM = path.resolve(
  import.meta.dirname,
  '../../../../target',
  process.env.QUINTRAY_PROFILE ?? 'debug',
  'quintray-desktop.exe',
);

/** Where `scripts/get-engines.ps1` puts them. */
export const ENGINES =
  process.env.QUINTRAY_ENGINES ?? path.resolve(import.meta.dirname, '../../../../../tools/engines');

interface Options {
  /** A data folder that was used before. */
  data?: string;
  /** What the person has chosen before. */
  settings?: Partial<Settings>;
  engines?: string;
  port?: number;
  /** Where LibreOffice is, if it is not installed. */
  libre?: string;
  /** A program from the installer. It has its own engines. */
  installed?: string;
}

/** A running Quintray with its own empty data folder, so tests never touch yours. */
export class Quintray {
  private constructor(
    readonly page: Page,
    readonly data: string,
    /** When the program was started, as in `Date.now()`. */
    readonly started: number,
    private readonly program: ChildProcess,
    private readonly browser: Browser,
    private readonly port: number,
  ) {}

  static async open(options: Options = {}): Promise<Quintray> {
    const data = options.data ?? mkdtempSync(path.join(tmpdir(), 'quintray-test-'));
    if (options.settings) {
      writeFileSync(path.join(data, 'settings.json'), JSON.stringify(options.settings));
    }
    const port = options.port ?? 9222 + Math.floor(Math.random() * 500);
    const orders = [`--remote-debugging-port=${port}`];
    // While `npm run test:offline` looks on, each window writes down where it wants to go.
    const logs = process.env.QUINTRAY_NET_LOGS;
    if (logs) orders.push(`--log-net-log=${path.join(logs, `${port}-${Date.now()}.json`)}`);
    const started = Date.now();
    const env: NodeJS.ProcessEnv = {
      ...process.env,
      QUINTRAY_ENGINES: options.engines ?? ENGINES,
      QUINTRAY_DATA_DIR: data,
      ...(options.libre && { QUINTRAY_LIBREOFFICE: options.libre }),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: orders.join(' '),
    };
    if (options.installed) delete env.QUINTRAY_ENGINES;
    const program = spawn(options.installed ?? PROGRAM, [], { stdio: 'inherit', env });
    const browser = await connect(`http://127.0.0.1:${port}`);
    const context = browser.contexts()[0];
    // On a busy PC the engine answers a moment before its window has a page.
    const page = context?.pages()[0] ?? (await context?.waitForEvent('page', { timeout: 10_000 }));
    if (!page) throw new Error('Quintray opened without a page');
    // The window shows an empty page for a moment before Quintray's own.
    await page.waitForURL(/tauri\.localhost/);
    await page.waitForFunction(() => (Reflect.get(window, 'quintray')?.house.frames ?? 0) > 0);
    return new Quintray(page, data, started, program, browser, port);
  }

  /** Lets a test go on while another window is in front, for example yours. */
  async pretendFocus(focused: boolean): Promise<void> {
    const session = await this.page.context().newCDPSession(this.page);
    await session.send('Emulation.setFocusEmulationEnabled', { enabled: focused });
  }

  stats(): Promise<typeof stats> {
    return this.page.evaluate(() => structuredClone(Reflect.get(window, 'quintray')));
  }

  /** Waits until the house has drawn nothing for a while, so every spring has ended. */
  async houseAtRest(): Promise<void> {
    let before = -1;
    let now = (await this.stats()).house.frames;
    while (now !== before) {
      await new Promise((later) => setTimeout(later, 600));
      before = now;
      now = (await this.stats()).house.frames;
    }
  }

  /** When the window was touched last, on the clock of the page. Your own pointer counts too. */
  private lastInput(): Promise<number> {
    return this.page.evaluate(() => {
      if (!Reflect.has(window, 'lastInput')) {
        const touched = () => Reflect.set(window, 'lastInput', performance.now());
        for (const name of ['pointermove', 'pointerdown', 'keydown', 'wheel', 'focus']) {
          window.addEventListener(name, touched, { capture: true, passive: true });
        }
        touched();
      }
      return Reflect.get(window, 'lastInput');
    });
  }

  /** Waits until nobody has touched the window for `ms`, then measures. Again, if somebody does. */
  async untouched<T>(ms: number, measure: () => Promise<T>): Promise<T> {
    for (;;) {
      const last = await this.lastInput();
      const now = await this.page.evaluate(() => performance.now());
      if (now - last < ms) {
        await new Promise((later) => setTimeout(later, ms - (now - last) + 20));
        continue;
      }
      const result = await measure();
      if ((await this.lastInput()) === last) return result;
      console.log('  somebody touched the window, so it waits again');
    }
  }

  /** Waits until the program has ended by itself. Gives back its exit code. */
  async ended(): Promise<number | null> {
    if (this.program.exitCode === null) {
      await Promise.race([
        new Promise((done) => this.program.once('exit', done)),
        new Promise((_, fail) => setTimeout(fail, 15_000, new Error('it is still running'))),
      ]);
    }
    return this.program.exitCode;
  }

  /** After the page has crashed, Playwright gives up on it. This looks at the window anew. */
  async pageAfterCrash(): Promise<Page> {
    for (let i = 0; i < 40; i++) {
      const browser = await connect(`http://127.0.0.1:${this.port}`);
      const page = browser.contexts()[0]?.pages()[0];
      if (page?.url().includes('tauri.localhost')) return page;
      await browser.close();
      await new Promise((later) => setTimeout(later, 250));
    }
    throw new Error('the page has not come back');
  }

  /** Ends one process of the browser engine, as if it had crashed. */
  killEngine(kind: 'page' | 'graphics' | 'all'): void {
    const which = {
      page: "$_.CommandLine -like '*--type=renderer*'",
      graphics: "$_.CommandLine -like '*--type=gpu-process*'",
      all: `$_.ParentProcessId -eq ${this.id}`,
    }[kind];
    const kill = `
      $all = Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'"
      $top = ($all | Where-Object ParentProcessId -eq ${this.id}).ProcessId
      $it = @($all | Where-Object { $_.ProcessId -eq $top -or $_.ParentProcessId -eq $top } | Where-Object { ${which} })
      if ($it.Count -ne 1) { throw "found $($it.Count)" }
      Stop-Process -Id $it.ProcessId -Force`;
    execFileSync('powershell', ['-NoProfile', '-Command', kill]);
  }

  /** As if Windows had ended it in the Task Manager. */
  async crash(): Promise<void> {
    const gone = new Promise((done) => this.program.once('exit', done));
    this.program.kill('SIGKILL');
    await gone;
  }

  /** How the program has started the browser engine. */
  engineArguments(): string {
    const ask = `(Get-CimInstance Win32_Process -Filter "ParentProcessId=${this.id} AND Name='msedgewebview2.exe'").CommandLine`;
    return execFileSync('powershell', ['-NoProfile', '-Command', ask], { encoding: 'utf8' });
  }

  get id(): number {
    return this.program.pid ?? 0;
  }

  async close({ keepData = false } = {}): Promise<void> {
    await this.browser.close();
    if (this.program.exitCode === null && this.program.signalCode === null) await this.crash();
    // WebView2 lets go of its files a moment after the window is gone.
    if (!keepData) rmSync(this.data, { recursive: true, force: true, maxRetries: 20 });
  }
}

async function connect(address: string): Promise<Browser> {
  const until = Date.now() + 20_000;
  for (;;) {
    try {
      return await chromium.connectOverCDP(address);
    } catch (error) {
      if (Date.now() > until) throw error;
      await new Promise((later) => setTimeout(later, 100));
    }
  }
}

export const test = base.extend<{ app: Quintray; settings: Partial<Settings> }>({
  settings: [{}, { option: true }],
  app: async ({ settings }, use) => {
    const app = await Quintray.open({ settings });
    await app.pretendFocus(true);
    await use(app);
    await app.close();
  },
});

export { expect } from '@playwright/test';

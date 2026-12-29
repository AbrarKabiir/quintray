import type {
  Drag,
  Engines,
  Format,
  FoundFile,
  JobNews,
  Kind,
  PastJob,
  Settings,
  Start,
  Wish,
} from './types/rust';

export type * from './types/rust';

/** What the window knows about the program behind it. Nothing else in `src` talks to Rust. */
export interface Core {
  start(): Promise<Start>;
  /** Looks at the first bytes of each file, and into folders. Everything is only read. */
  look(paths: string[]): Promise<FoundFile[]>;
  /** Windows' own dialog. Empty when it was closed without a choice. */
  chooseFiles(): Promise<string[]>;
  /** Files, or a picture, that were copied before. */
  paste(): Promise<string[]>;
  /** Puts the wishes in the queue. News about them comes through `onJobs`. */
  convert(wishes: Wish[]): Promise<void>;
  cancel(job: number): void;
  cancelAll(): void;
  /** Opens the folder and marks the file. The file itself is never opened. */
  show(path: string): void;
  /** Windows' own dialog. `null` when it was closed without a choice. */
  chooseFolder(): Promise<string | null>;
  save(settings: Settings): Promise<void>;
  /** Starts every engine once to see whether it is there. */
  engines(): Promise<Engines>;
  showLicences(): void;
  /** The jobs that have ended, newest first. */
  history(): Promise<PastJob[]>;
  forgetHistory(): Promise<void>;
  onJobs(listener: (news: JobNews[]) => void): Unlisten;
  onDrag(listener: (drag: Drag) => void): Unlisten;
  /** The person wants to close the window while files are converted. `close` or `stayOpen` answers. */
  onClosing(listener: () => void): Unlisten;
  /** Stops all work and ends the program. */
  close(): void;
  stayOpen(): void;
}

export type Unlisten = () => void;

export interface FormatFacts {
  id: Format;
  name: string;
  kind: Kind;
  targets: Format[];
  /** The most likely wish. */
  usual: Format | null;
}

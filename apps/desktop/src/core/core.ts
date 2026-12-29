import type { Season } from '../scene/seasons';

/** What the window knows about the program behind it. Nothing else in `src` talks to Rust. */
export interface Core {
  start(): Promise<Start>;
  /** Looks at the first bytes of each file. The files are only read. */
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
}

export type Unlisten = () => void;

export type Kind = 'picture' | 'video' | 'sound';

export type Format =
  | ('jpg' | 'png' | 'webp' | 'avif' | 'tiff' | 'bmp' | 'heic' | 'gif')
  | ('mp4' | 'mkv' | 'webm' | 'mov' | 'avi')
  | ('mp3' | 'm4a' | 'wav' | 'flac' | 'ogg');

export interface FormatFacts {
  id: Format;
  name: string;
  kind: Kind;
  targets: Format[];
  /** The most likely wish. */
  usual: Format | null;
}

export interface Start {
  settings: Settings;
}

export interface Settings {
  season: Season;
  /** Where new files go. `null` means next to each original. */
  folder: string | null;
  /** Off until asked for. */
  sound: boolean;
  /** From 0 to 1. */
  volume: number;
  /** The first page has been seen. */
  welcomed: boolean;
}

export type EngineId = 'ffmpeg' | 'imagemagick';

export interface Engines {
  list: { id: EngineId; version: string | null }[];
  /** The graphics chip that makes videos, if there is one. */
  chip: string | null;
}

export interface PastJob {
  id: number;
  input: string;
  /** Seconds since 1970. */
  ended: number;
  end: /** `there` is false when the new file has been moved or deleted. */
    | { is: 'done'; path: string; there: boolean }
    | { is: 'failed'; reason: string }
    | { is: 'cancelled' };
}

export interface FoundFile {
  path: string;
  name: string;
  bytes: number;
  format: Format | null;
  /** Why it cannot be converted. */
  trouble: 'empty' | 'unknown' | 'folder' | 'gone' | null;
}

export interface Wish {
  /** Chosen by the window, so that no news can arrive before it knows the number. */
  job: number;
  path: string;
  to: Format;
  smallest: boolean;
  /** `null` means next to the original. */
  folder: string | null;
}

/** What the person can do after a failure. */
export type NextStep = 'again' | 'other-format' | 'other-copy' | 'other-folder' | 'engine' | 'none';

export type JobState =
  | { is: 'queued' }
  /** `share` goes from 0 to 1, and stays 0 when the engine gives no number. */
  | { is: 'running'; share: number }
  | { is: 'checking' }
  | { is: 'done'; path: string; proof: string; notes: string[] }
  | { is: 'failed'; reason: string; next: NextStep; log: string }
  | { is: 'cancelled' };

export interface JobNews {
  job: number;
  state: JobState;
}

export type Drag = { is: 'over' } | { is: 'gone' } | { is: 'dropped'; paths: string[] };

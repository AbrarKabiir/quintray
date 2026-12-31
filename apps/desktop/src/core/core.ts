import type {
  Drag,
  Engines,
  FolderFor,
  Format,
  FoundFile,
  Glance,
  JobNews,
  Kind,
  Language,
  Limit,
  Named,
  OfficeFound,
  PackSeen,
  PackWords,
  PaperWish,
  PastJob,
  Room,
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
  /** Windows' own dialog, with what this room takes. Empty when nothing was chosen. */
  chooseFiles(room: Room): Promise<string[]>;
  /** Files, or a picture, that were copied before. */
  paste(): Promise<string[]>;
  /** Puts the wishes in the queue. News about them comes through `onJobs`. */
  convert(wishes: Wish[]): Promise<void>;
  /** The same for the jobs of the office and of the post room. */
  work(wishes: PaperWish[]): Promise<void>;
  /** How many pages a PDF has, and what its owner allows. */
  glance(path: string): Promise<Glance>;
  /** Small pictures of pages as addresses for `<img>`. `first` counts from 0. */
  drawPages(path: string, first: number, count: number, dpi: number): Promise<string[]>;
  /** Which programs for Office files are on this PC. */
  office(): Promise<OfficeFound>;
  /** What scans can be written in. */
  languages(): Promise<Language[]>;
  /** Opens the folder where more languages go. */
  showLanguages(): void;
  /** What files may be at most, for each place they can go to. */
  limits(): Promise<Limit[]>;
  /** Keeps the whole list and gives it back in good order. Throws a sentence when it cannot. */
  saveLimits(all: Limit[]): Promise<Limit[]>;
  /** Back to the ones that Quintray came with. */
  resetLimits(): Promise<Limit[]>;
  /** False when it did not work. */
  copyText(text: string): Promise<boolean>;
  cancel(job: number): void;
  cancelAll(): void;
  /** Opens the folder and marks the file. The file itself is never opened. */
  show(path: string): void;
  /** Which of these are folders. */
  folders(paths: string[]): Promise<string[]>;
  /** What an assignment would contain, and what stays at home. */
  packList(root: string, putBack: string[]): Promise<PackSeen>;
  /** The name of an assignment, or what is still missing in it. */
  packName(pattern: string, words: PackWords): Promise<Named>;
  /** Windows' own dialog. `null` when it was closed without a choice. */
  chooseFolder(what: FolderFor): Promise<string | null>;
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

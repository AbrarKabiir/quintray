import type {
  Added,
  Aim,
  Answer,
  Card,
  CardPage,
  CardPlace,
  Cards,
  CardWords,
  Checked,
  Deadline,
  Drag,
  Engines,
  Exercise,
  FolderFor,
  Format,
  FoundFile,
  FoundPicture,
  FoundText,
  Glance,
  IndexNews,
  JobNews,
  Kind,
  Language,
  Limit,
  Named,
  NewCards,
  NewDates,
  NotSearched,
  OfficeFound,
  Opened,
  PackSeen,
  PackWords,
  PaperWish,
  PastJob,
  Room,
  Searched,
  Settings,
  Start,
  StudyDay,
  Topic,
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
  /** Where Quintray looks, and how much it knows. The changes below give the same back. */
  searched(): Promise<Searched>;
  addFolders(paths: string[]): Promise<Added>;
  removeFolder(id: number): Promise<Searched>;
  readPhotos(id: number, yes: boolean): Promise<Searched>;
  /** Is 3/4 the third of April? */
  dayFirst(yes: boolean): Promise<Searched>;
  photosAreIn(languages: string[]): Promise<Searched>;
  forgetEverything(): Promise<Searched>;
  /** What is left out in a folder. */
  notSearched(id: number): Promise<NotSearched[]>;
  search(asked: string, most: number): Promise<Answer>;
  /** The words around a place. `null` when the index does not know it any more. */
  seeFound(path: string, spot: string, asked: string): Promise<FoundText | null>;
  /** The page itself, if it is a page or a photo. */
  pictureOfFound(path: string, spot: string, asked: string): Promise<FoundPicture | null>;
  /** Opens a file that was found, or its folder when opening it would run it. */
  openFound(path: string): Promise<Opened>;
  pauseIndex(yes: boolean): void;
  lookAgain(): void;
  /** How it stands with the cards of today, with the one that is asked now. */
  studyDay(): Promise<StudyDay>;
  /** 1 is again, 2 hard, 3 good and 4 easy. The next card comes back. */
  answerCard(id: number, grade: number): Promise<StudyDay>;
  /** Undoes the last answer of today. */
  takeBack(): Promise<StudyDay>;
  /** Is that the answer of this card? */
  compare(id: number, said: string): Promise<boolean>;
  answeredToday(): Promise<Card[]>;
  setAim(aim: Aim): Promise<StudyDay>;
  /** The cards with all of these words, the newest first. */
  cards(asked: string, skip: number, most: number): Promise<Cards>;
  /** Gives back which card it is. Throws a sentence when something is missing. */
  addCard(words: CardWords, place: CardPlace | null): Promise<number>;
  changeCard(id: number, words: CardWords): Promise<void>;
  deleteCard(id: number): Promise<void>;
  bringBackCard(id: number): Promise<void>;
  /** The page that a card came from, wherever its file is now. */
  cardPage(id: number): Promise<CardPage | null>;
  importCards(path: string): Promise<NewCards>;
  /** Gives back where the text file is. */
  exportCards(folder: string): Promise<string>;
  makeExercise(topic: Topic): Promise<Exercise>;
  /** A wrong answer becomes a card. */
  checkExercise(topic: Topic, seed: string, said: string): Promise<Checked>;
  /** The next one first. */
  deadlines(): Promise<Deadline[]>;
  importDeadlines(path: string): Promise<NewDates>;
  finishDeadline(id: number, yes: boolean): Promise<void>;
  /** With all that repeat with it. */
  leaveOutDeadline(id: number, yes: boolean): Promise<void>;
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
  /** What the index does. The last news comes at once. */
  onIndex(listener: (news: IndexNews) => void): Unlisten;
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

// Written by src-tauri/tests/same_types.rs. Do not edit it here.

export type Kind = "picture" | "video" | "sound";

export type Format = "jpg" | "png" | "webp" | "avif" | "tiff" | "bmp" | "heic" | "gif" | "mp4" | "mkv" | "webm" | "mov" | "avi" | "mp3" | "m4a" | "wav" | "flac" | "ogg";

export type Season = "winter" | "summer";

/**
 * How an assignment is named. It stays on this PC, like everything here.
 */
export type Assignment = { 
/**
 * Words in {} are filled in.
 */
pattern: string, 
/**
 * Of the person, at the university.
 */
id: string, name: string, 
/**
 * The one from the last time.
 */
course: string, };

/**
 * A value that is missing in the file, because it is new, gets its default.
 */
export type Settings = { season: Season, 
/**
 * Where new files go. `null` means next to each original.
 */
folder: string | null, 
/**
 * Off until asked for.
 */
sound: boolean, 
/**
 * From 0 to 1.
 */
volume: number, 
/**
 * The first page has been seen.
 */
welcomed: boolean, 
/**
 * Word, Excel and PowerPoint may be used, although they connect to Microsoft by themselves.
 * `null` until somebody has answered.
 */
microsoft: boolean | null, assignment: Assignment, 
/**
 * Files are read in for the search on battery too.
 */
indexOnBattery: boolean, };

export type Start = { settings: Settings, 
/**
 * The page before this one stopped working, and its jobs were stopped.
 */
crashed: boolean, };

export type Trouble = "empty" | "unknown" | "folder" | "gone" | "too-many" | "password" | "old-office";

export type Paper = "pdf" | "word" | "excel" | "powerpoint";

export type FoundFile = { path: string, name: string, bytes: number, 
/**
 * By its content. The name may promise something else.
 */
format: Format | null, 
/**
 * A file for the office. A photo is none, but it can be a page all the same.
 */
paper: Paper | null, 
/**
 * Why nothing can be done with it.
 */
trouble: Trouble | null, };

/**
 * A room that takes files.
 */
export type Room = "convert" | "documents" | "share" | "find" | "study";

/**
 * For what a folder is chosen.
 */
export type FolderFor = "save" | "pack" | "search" | "cards";

/**
 * A file, or a whole folder that stays at home.
 */
export type LeftOut = { path: string, 
/**
 * 1 for a file.
 */
files: number, bytes: number, why: string, 
/**
 * The person can put it back. Something that leads elsewhere never comes along.
 */
mayReturn: boolean, };

/**
 * What an assignment would contain.
 */
export type PackSeen = { "is": "seen", 
/**
 * So many files come along, with so many bytes.
 */
count: number, bytes: number, 
/**
 * The first ones of them, inside the folder.
 */
files: Array<string>, leftOut: Array<LeftOut>, } | { "is": "refused", reason: string, };

/**
 * What the name of an assignment is made of.
 */
export type PackWords = { id: string, course: string, task: string, name: string, date: string, };

/**
 * The name of an assignment, or what is still missing.
 */
export type Named = { name: string | null, problem: string | null, };

/**
 * What a glance into a PDF tells.
 */
export type Glance = { "is": "opens", pages: number, 
/**
 * Its pages are photos.
 */
scan: boolean, signed: boolean, 
/**
 * What its owner allows.
 */
mayChange: boolean, mayCopy: boolean, } | { "is": "refused", reason: string, };

export type Wish = { 
/**
 * Chosen by the page, so that no news can arrive before it knows the number.
 */
job: number, path: string, to: Format, smallest: boolean, 
/**
 * `null` means next to the original.
 */
folder: string | null, };

export type Leaf = { 
/**
 * From 0.
 */
page: number, 
/**
 * To the right: 0, 90, 180 or 270.
 */
turn: number, };

/**
 * What a file may be at most, in one place. It has a size, a width, or both.
 */
export type Limit = { name: string, bytes: number | null, 
/**
 * In pixels, for photos and videos.
 */
width: number | null, };

export type Work = { "does": "join" } | { "does": "arrange", leaves: Array<Leaf>, } | { "does": "split-every", pages: number, } | { "does": "split-at", parts: Array<[number, number]>, } | { "does": "shrink", smallest: boolean, } | { "does": "pictures", to: Format, dpi: number, } | { "does": "album" } | { "does": "to-pdf", microsoft: boolean, } | { "does": "fit", 
/**
 * `null` when any size is fine.
 */
limit: Limit | null, clean: boolean, 
/**
 * Save the smallest one when nothing fits.
 */
orSmallest: boolean, } | { "does": "pack", 
/**
 * Without ".zip".
 */
name: string, 
/**
 * Inside the folder.
 */
putBack: string[], 
/**
 * The ZIP may have so many bytes.
 */
most: number | null, } | { "does": "to-word", microsoft: boolean, } | { "does": "read", languages: Array<string>, 
/**
 * A PDF that looks like the scan, and not only the text.
 */
pdf: boolean, };

/**
 * One job of the office. Some take many files and make one.
 */
export type PaperWish = { job: number, paths: string[], work: Work, 
/**
 * `null` means next to the first original.
 */
folder: string | null, };

/**
 * What the person can do after a failure.
 */
export type NextStep = "again" | "other-format" | "other-copy" | "other-folder" | "ask-first" | "read-scan" | "smallest" | "engine" | "none";

export type PageToCheck = { 
/**
 * From 1.
 */
page: number, 
/**
 * So many words are not in the Word file. With 0, the page only looks different.
 */
missing: number, 
/**
 * The first few of them.
 */
words: Array<string>, };

/**
 * A pair is always: in the PDF, and in the Word file.
 */
export type Report = { pages: [number, number], words: [number, number], pictures: [number, number], 
/**
 * Only in the Word file. In a PDF a table is just lines and letters.
 */
tables: number, lookAt: Array<PageToCheck>, };

export type ReadLine = { 
/**
 * Something separates it from the line above.
 */
starts: boolean, 
/**
 * Every second piece is unclear, and the first one is not. Most lines have only one.
 */
pieces: Array<string>, };

export type ReadPage = { lines: Array<ReadLine>, };

export type JobState = { "is": "queued" } | { "is": "running", 
/**
 * Goes from 0 to 1, and stays 0 when the engine gives no number.
 */
share: number, } | { "is": "checking" } | { "is": "done", path: string, proof: string, notes: Array<string>, 
/**
 * How large it is, when the job was about that.
 */
bytes?: number, 
/**
 * What became of a PDF that is a Word file now.
 */
report?: Report, 
/**
 * The words of a scan, page by page.
 */
reading?: Array<ReadPage>, } | { "is": "failed", reason: string, next: NextStep, 
/**
 * Nothing is wrong: the original can be sent as it is.
 */
fine?: boolean, 
/**
 * The size it can have, when the limit is out of reach.
 */
smallest?: number, log: string, } | { "is": "cancelled" };

export type JobNews = { job: number, state: JobState, };

export type EngineId = "ffmpeg" | "imagemagick" | "qpdf" | "pdfium" | "tesseract";

export type EngineFound = { id: EngineId, 
/**
 * `null` when it is missing or does not start.
 */
version: string | null, };

/**
 * Which programs for Office files are on this PC. They do not come with Quintray.
 */
export type OfficeFound = { word: boolean, excel: boolean, powerpoint: boolean, libre: boolean, };

/**
 * Something that a scan can be written in.
 */
export type Language = { 
/**
 * Such as "eng".
 */
code: string, name: string, };

export type Engines = { list: Array<EngineFound>, 
/**
 * The graphics chip that makes videos, if there is one.
 */
chip: string | null, office: OfficeFound, };

export type PastEnd = { "is": "done", path: string, 
/**
 * False when the new file has been moved or deleted.
 */
there: boolean, } | { "is": "failed", reason: string, } | { "is": "cancelled" };

/**
 * A job that has ended.
 */
export type PastJob = { id: number, input: string, 
/**
 * Seconds since 1970.
 */
ended: number, end: PastEnd, };

/**
 * Files over the window.
 */
export type Drag = { "is": "over" } | { "is": "gone" } | { "is": "dropped", paths: Array<string>, };

/**
 * A folder with everything in it, or a single file.
 */
export type SearchedFolder = { id: number, path: string, 
/**
 * The words on photos and scans are read too.
 */
photos: boolean, 
/**
 * So many files can be found.
 */
files: number, leftOut: number, 
/**
 * Photos and scans that nobody has read.
 */
unread: number, 
/**
 * False when the stick is not in, or the folder was moved.
 */
there: boolean, };

/**
 * Where Quintray looks.
 */
export type Searched = { folders: Array<SearchedFolder>, 
/**
 * Whether 3/4 in a chat is the third of April. `null` when nobody has said it.
 */
dayFirst: boolean | null, 
/**
 * So many chats leave that open.
 */
dayOrMonth: number, 
/**
 * What photos and scans are written in.
 */
languages: Array<string>, };

/**
 * A file whose words cannot be found.
 */
export type NotSearched = { path: string, why: string, };

/**
 * What came of adding folders. Each path that was refused has its reason.
 */
export type Added = { searched: Searched, refused: Array<NotSearched>, };

export type Waits = "paused" | "busy" | "battery";

/**
 * What the index does now.
 */
export type IndexNews = { "is": "rest" } | { "is": "working", done: number, total: number, 
/**
 * The name of the file.
 */
now: string, 
/**
 * The words on photos are read. That takes long for each.
 */
photos: boolean, } | { "is": "waiting", why: Waits, } | { "is": "failed", reason: string, };

/**
 * Where in a file it stands.
 */
export type Spot = { 
/**
 * "page 18". Empty for a file without places.
 */
words: string, 
/**
 * The page gives it back to see more of this place, and does not look into it.
 */
key: string, };

/**
 * A few words of the file. What was asked for is marked.
 */
export type Said = { text: string, marked: boolean, };

/**
 * One place where the words stand.
 */
export type Sighting = { spot: Spot, said: Array<Said>, };

/**
 * A file in which the words stand.
 */
export type Hit = { path: string, name: string, 
/**
 * The best place first.
 */
places: Array<Sighting>, };

/**
 * A word that is there, but never together with the others.
 */
export type Alone = { word: string, files: number, };

export type Answer = { hits: Array<Hit>, 
/**
 * There are more files than were asked for.
 */
more: boolean, 
/**
 * When nothing was found: the same question with words that are there.
 */
instead: string | null, alone: Array<Alone>, };

/**
 * The words around a place that was found, with their lines.
 */
export type FoundText = { parts: Array<Said>, 
/**
 * Which of the parts was found here.
 */
first: number | null, 
/**
 * More of the file stands before it, and behind it.
 */
startsLater: boolean, goesOn: boolean, };

/**
 * The page itself, or the photo.
 */
export type FoundPicture = { src: string, 
/**
 * Where the words are, as parts of its width and height: left, top, width, height.
 */
marks: Array<[number, number, number, number]>, };

/**
 * What came of a click on a file.
 */
export type Opened = "file" | "folder" | "gone";

/**
 * How an answer is compared that somebody types.
 */
export type Typed = "text" | "number" | "digits";

export type CardWords = { front: string, back: string, 
/**
 * How to get to the answer. Often empty.
 */
working: string, tags: Array<string>, 
/**
 * `null` when the card is only turned over.
 */
typed: Typed | null, };

export type CardFrom = { name: string, 
/**
 * "page 18"
 */
place: string, };

export type Card = { id: number, words: CardWords, 
/**
 * The page that it was made from.
 */
from: CardFrom | null, };

/**
 * The place that was found, for a new card.
 */
export type CardPlace = { path: string, spot: string, asked: string, };

/**
 * Some of the cards.
 */
export type Cards = { cards: Array<Card>, 
/**
 * How many fit the question, and how many there are.
 */
count: number, all: number, };

/**
 * What came of a text file with cards.
 */
export type NewCards = { added: number, already: number, notCards: number, 
/**
 * They had a picture or a sound, which is left out.
 */
withMedia: number, };

export type Aim = { 
/**
 * Of 100 cards that come back, so many should still be known.
 */
known: number, newADay: number, };

/**
 * The card that is asked now.
 */
export type Asked = { card: Card, isNew: boolean, 
/**
 * After how many days it comes back: again, hard, good, easy. 0 is today.
 */
days: [number, number, number, number], };

/**
 * How it stands with the cards of today. Days are written as "2027-01-31".
 */
export type StudyDay = { 
/**
 * It begins at four in the morning.
 */
today: string, 
/**
 * So many cards are left for today, and so many of them are new.
 */
open: number, new: number, 
/**
 * New ones that wait for another day.
 */
later: number, answered: number, 
/**
 * How many cards there are.
 */
all: number, 
/**
 * The next day with cards after this one.
 */
next: string | null, 
/**
 * Somebody has answered a card later than now, so the clock of the PC is wrong, or it was.
 */
clockIsBehind: boolean, 
/**
 * The file with the cards was damaged. This says what is used instead.
 */
notice: string | null, asks: Asked | null, aim: Aim, };

export type PageIs = "here" | "changed" | "gone" | "outside";

/**
 * The page that a card came from, as it is now.
 */
export type CardPage = { is: PageIs, path: string, name: string, spot: Spot, asked: string, };

export type Topic = "numbers" | "floats" | "subnets" | "truth-tables";

/**
 * A question that was made up on the spot.
 */
export type Exercise = { topic: Topic, 
/**
 * The page gives it back with the answer. It has too many digits for a number there.
 */
seed: string, question: string, 
/**
 * How the answer is written, such as "8 digits".
 */
form: string, };

export type Checked = { right: boolean, answer: string, 
/**
 * The steps that a person would write.
 */
working: Array<string>, 
/**
 * What was wrong is a card now. False when there was one already.
 */
kept: boolean | null, };

export type Deadline = { id: number, title: string, note: string, place: string, 
/**
 * Mostly the name of the course.
 */
subject: string, day: string, 
/**
 * "23:59", on the clock of this PC. `null` for the whole day.
 */
time: string | null, repeats: boolean, done: boolean, over: boolean, };

/**
 * What came of a calendar file.
 */
export type NewDates = { added: number, changed: number, already: number, cancelled: number, over: number, unclear: number, unknownZone: number, };

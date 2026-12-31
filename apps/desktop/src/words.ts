/** Sentences the app says in more than one place. The tone is set in docs/DESIGN.md under "Words". */

export function howManyReady(ready: number, all: number): string {
  if (all === 1) return ready === 1 ? 'Your file is ready' : 'Your file is not ready';
  if (all === 2 && ready === 2) return 'Both files are ready';
  if (all === 2 && ready === 0) return 'Neither file is ready';
  if (ready === all) return `All ${all} files are ready`;
  if (ready === 0) return `None of the ${all} are ready`;
  return `${ready} of ${all} ${ready === 1 ? 'is' : 'are'} ready`;
}

/** "3.2 MB". Cut off, not rounded, like in `crates/core/src/output.rs`. */
export function size(bytes: number): string {
  for (const [unit, name] of [
    [1e9, 'GB'],
    [1e6, 'MB'],
    [1e3, 'KB'],
  ] as const) {
    if (bytes >= unit) {
      const tenths = Math.floor((bytes * 10) / unit) / 10;
      return `${tenths < 100 ? tenths : Math.floor(tenths)} ${name}`;
    }
  }
  return `${bytes} bytes`;
}

/** The last name in a path. */
export const lastPart = (path: string): string => path.split(/[\\/]/).filter(Boolean).pop() ?? path;

const folderOf = (path: string) => path.slice(0, path.lastIndexOf('\\'));

/** Where new files are. A pasted picture has no folder of its own, so its new file is elsewhere. */
export function savedWhere(
  places: readonly { from: string; to: string }[],
  folder: string | null,
): string {
  const beside = places.every(({ from, to }) => folderOf(from) === folderOf(to));
  if (!folder && beside) return 'Saved next to the original.';
  return `Saved in ${lastPart(folderOf(places[0]?.to ?? '') || (folder ?? ''))}.`;
}

/** The programs that do the work. */
export const ENGINES = {
  ffmpeg: { name: 'FFmpeg', makes: 'videos and sound', licence: 'GPL 3.' },
  imagemagick: {
    name: 'ImageMagick',
    makes: 'pictures',
    licence: 'ImageMagick licence.',
  },
  qpdf: {
    name: 'qpdf',
    makes: 'joining and cutting PDFs',
    licence: 'Apache 2.0.',
  },
  pdfium: {
    name: 'PDFium',
    makes: 'reading and drawing PDFs',
    licence: 'BSD, 3 clauses.',
  },
  tesseract: {
    name: 'Tesseract',
    makes: 'reading scans',
    licence: 'Apache 2.0.',
  },
} as const;

/** "Word", "Word and Excel", "Word, Excel and PowerPoint". */
export const list = (words: readonly string[]): string =>
  words.length < 2
    ? words.join('')
    : `${words.slice(0, -1).join(', ')} and ${words[words.length - 1]}`;

export const TOOL_NAMES = {
  convert: 'Convert',
  documents: 'Documents',
  share: 'Share',
  find: 'Find',
  study: 'Study',
} as const;

/** What the dark rooms promise. It follows SPEC section 4. */
export const COMING = {
  find: {
    room: 'library',
    version: '0.4',
    plans: [
      'search lectures, code, chats and photos at once',
      'show the page or the line where it says so',
      'open the file at a click',
    ],
  },
  study: {
    room: 'attic',
    version: '0.5',
    plans: [
      'ask you today’s cards',
      'show the working, step by step',
      'let you practise subnets, binary and truth tables',
      'remind you of deadlines',
    ],
  },
} as const;

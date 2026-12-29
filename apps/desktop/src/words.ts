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

/** The programs that do the work. `without` is what still works when one is missing. */
export const ENGINES = {
  ffmpeg: { name: 'FFmpeg', makes: 'videos and sound', without: 'Pictures', licence: 'GPL 3.' },
  imagemagick: {
    name: 'ImageMagick',
    makes: 'pictures',
    without: 'Videos and sound',
    licence: 'ImageMagick licence.',
  },
} as const;

export const TOOL_NAMES = {
  convert: 'Convert',
  documents: 'Documents',
  share: 'Share',
  find: 'Find',
  study: 'Study',
} as const;

/** What the dark rooms promise. It follows SPEC section 4. */
export const COMING = {
  documents: {
    room: 'office',
    version: '0.2',
    plans: [
      'join, split and shrink PDFs',
      'make PDFs from Word, PowerPoint and Excel',
      'turn a PDF into Word and show what was kept',
      'read the text from a scan',
    ],
  },
  share: {
    room: 'post room',
    version: '0.3',
    plans: [
      'make a file fit a limit, such as 10 MB',
      'know the limits of the portal, WhatsApp and Teams',
      'remove the location from photos',
      'pack an assignment and check that it opens',
    ],
  },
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

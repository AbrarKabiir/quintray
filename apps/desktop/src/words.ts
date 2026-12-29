/** Sentences the app says in more than one place. The tone is set in docs/DESIGN.md under "Words". */

export function howManyReady(ready: number, all: number): string {
  if (all === 1) return ready === 1 ? 'Your file is ready' : 'Your file is not ready';
  if (ready === all) return `All ${all} files are ready`;
  if (ready === 0) return `None of the ${all} are ready`;
  return `${ready} of ${all} ${ready === 1 ? 'is' : 'are'} ready`;
}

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

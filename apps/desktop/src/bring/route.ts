import type { FoundFile, Room } from '../core/core';
import { facts } from '../core/formats';

export const isPhoto = ({ format }: FoundFile): boolean =>
  format !== null && facts(format).kind === 'picture' && facts(format).usual !== null;
export const isVideo = ({ format }: FoundFile): boolean =>
  format !== null && facts(format).kind === 'video';

/** Does the room do something with it that the others do not? */
const TAKES: Record<Room, (file: FoundFile) => boolean> = {
  // The library takes everything before anybody looks into it.
  find: () => false,
  // The attic takes its own by their names.
  study: () => false,
  convert: ({ format }) => format !== null,
  documents: (file) => file.paper !== null || isPhoto(file),
  share: (file) => file.paper === 'pdf' || isPhoto(file) || isVideo(file),
};

/**
 * Which room the files belong to. In the office a photo is a page, in the post room it is something
 * to send, and everywhere else it is a photo.
 */
export function roomFor(found: readonly FoundFile[], open: Room): Room {
  const known = found.filter(({ paper, format }) => paper || format);
  // The open room says what is wrong with files that nobody knows.
  if (open !== 'convert' && (known.length === 0 || found.some(TAKES[open]))) return open;
  if (found.some(TAKES.convert)) return 'convert';
  return known.length > 0 ? 'documents' : 'convert';
}

type Reason = NonNullable<FoundFile['trouble']> | 'gif' | 'paper' | 'media';

const same = (words: string): [string, string] => [words, words];

/** For one file, and for more. */
const WHY: Record<Exclude<Reason, 'unknown'>, [string, string]> = {
  folder: ['it is a folder', 'they are folders'],
  empty: ['it is empty', 'they are empty'],
  gone: ['it cannot be opened', 'they cannot be opened'],
  'too-many': same('500 files from folders are the most at once'),
  password: [
    'it has a password. Save a copy without one, and bring that',
    'they have passwords. Save copies without them, and bring those',
  ],
  'old-office': [
    'it is in the format from before 2007. Open it in Office and save it in the new one',
    'they are in the format from before 2007. Open them in Office and save them in the new one',
  ],
  gif: same('Quintray can make a GIF, but it cannot change one'),
  paper: ['it belongs in Documents', 'they belong in Documents'],
  media: ['it belongs in Convert', 'they belong in Convert'],
};
const KNOWS: Record<Room, string> = {
  find: 'folders, chats and documents',
  study: 'text files with cards, and calendars',
  convert: 'photos, videos and sound',
  documents: 'documents and photos of pages',
  share: 'photos, videos and PDFs',
};

function reasonOf({ trouble, paper, format }: FoundFile): Reason {
  if (trouble) return trouble;
  if (paper) return 'paper';
  return format === 'gif' ? 'gif' : format ? 'media' : 'unknown';
}

/** Says which files this room does not take and why, or nothing. */
export function leftOut(files: readonly FoundFile[], room: Room): string {
  const parts = [...Map.groupBy(files, reasonOf)].map(([reason, those]) => {
    const names =
      those.length > 2 ? `${those.length} files` : those.map((file) => file.name).join(' and ');
    const words = reason === 'unknown' ? same(`this room only knows ${KNOWS[room]}`) : WHY[reason];
    return `${names}, because ${words[those.length > 1 ? 1 : 0]}.`;
  });
  return parts.length > 0 ? `Left out: ${parts.join(' ')}` : '';
}

import type { FoundFile } from '../core/core';
import { facts } from '../core/formats';

export const isPhoto = ({ format }: FoundFile): boolean =>
  format !== null && facts(format).kind === 'picture' && facts(format).usual !== null;

/** Which room the files belong to. In the office a photo is a page, everywhere else it is a photo. */
export function roomFor(found: readonly FoundFile[], inOffice: boolean): Room {
  if (inOffice) {
    // Whoever drops only videos on the office has the wrong room open.
    const nothing = !found.some((file) => file.paper || isPhoto(file));
    const foreign = found.some(({ format }) => format !== null);
    return nothing && foreign ? 'convert' : 'documents';
  }
  const forWorkshop = found.some(({ format }) => format !== null);
  return !forWorkshop && found.some(({ paper }) => paper) ? 'documents' : 'convert';
}

type Room = 'convert' | 'documents';
type Reason = NonNullable<FoundFile['trouble']> | 'elsewhere';

const same = (words: string): [string, string] => [words, words];

/** For one file, and for more. */
const WHY: Record<Exclude<Reason, 'unknown' | 'elsewhere'>, [string, string]> = {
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
};
const KNOWS: Record<Room, string> = {
  convert: 'photos, videos and sound',
  documents: 'documents and photos of pages',
};
const OTHER: Record<Room, string> = { convert: 'Documents', documents: 'Convert' };

/** Says which files this room does not take and why, or nothing. */
export function leftOut(files: readonly FoundFile[], room: Room): string {
  const reasonOf = (file: FoundFile): Reason =>
    file.trouble ?? (file.paper || file.format ? 'elsewhere' : 'unknown');
  const words = (reason: Reason): [string, string] => {
    if (reason === 'unknown') return same(`this room only knows ${KNOWS[room]}`);
    if (reason === 'elsewhere')
      return [`it belongs in ${OTHER[room]}`, `they belong in ${OTHER[room]}`];
    return WHY[reason];
  };
  const parts = [...Map.groupBy(files, reasonOf)].map(([reason, those]) => {
    const names =
      those.length > 2 ? `${those.length} files` : those.map((file) => file.name).join(' and ');
    return `${names}, because ${words(reason)[those.length > 1 ? 1 : 0]}.`;
  });
  return parts.length > 0 ? `Left out: ${parts.join(' ')}` : '';
}

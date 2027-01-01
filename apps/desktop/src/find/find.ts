import type { Answer, IndexNews, Searched, SearchedFolder } from '../core/core';
import { lastPart, list } from '../words';

const number = (n: number) => n.toLocaleString('en');
const count = (n: number, one: string, more = `${one}s`) => `${number(n)} ${n === 1 ? one : more}`;

/** How many files can be found, in all folders together. */
export const files = ({ folders }: Searched): number =>
  folders.reduce((all, folder) => all + folder.files, 0);

/** What stands below the title while nobody searches. */
export function invitation(searched: Searched, news: IndexNews): string {
  const all = files(searched);
  if (all === 0) {
    return news.is === 'working'
      ? 'Quintray reads your files now. You can search while it does.'
      : 'Nothing that can be searched is in your folders yet.';
  }
  return `${count(all, 'file')} can be searched, with their code, chats and slides.`;
}

/** The one line about the index. `null` while everything is as it should be. */
export function progress(news: IndexNews): { title: string; about: string } | null {
  switch (news.is) {
    case 'rest':
      return null;
    case 'working':
      return {
        title: `${news.photos ? 'Looking at photo' : 'Reading file'} ${number(
          Math.min(news.done + 1, news.total),
        )} of ${number(news.total)}`,
        about: news.now,
      };
    case 'waiting':
      return {
        paused: {
          title: 'Reading is paused',
          about: 'What is new in your folders cannot be found yet.',
        },
        busy: {
          title: 'Your files come first',
          about: 'Reading goes on when they are ready.',
        },
        battery: {
          title: 'Waiting for the plug',
          about: 'Reading takes power, and this PC runs on its battery.',
        },
      }[news.why];
    case 'failed':
      return { title: 'Reading has stopped', about: news.reason };
  }
}

/** Read aloud when an answer is there. */
export function heard(asked: string, answer: Answer): string {
  const { hits, more } = answer;
  if (hits.length === 0) return nothing(asked);
  const found = more ? `More than ${count(hits.length, 'file')}` : count(hits.length, 'file');
  return `${found} with “${asked}”`;
}

/** Long questions would fill the panel. */
const short = (text: string) => (text.length > 40 ? `${text.slice(0, 40).trimEnd()}…` : text);

export const nothing = (asked: string): string => `Nothing says “${short(asked)}”`;

/** What could help when nothing was found. */
export function advice(answer: Answer, news: IndexNews): string {
  if (news.is === 'working') return 'Not all files are read yet. Try again in a moment.';
  if (answer.instead) return 'These words are close to it:';
  if (answer.alone.length > 0) return 'These words are never in one place. Alone they are in:';
  return 'Try fewer letters, or another word.';
}

/** "Page 18", at the beginning of a line. */
export const capital = (words: string): string => words.charAt(0).toUpperCase() + words.slice(1);

/** What the sheet beside a name says. */
export function sheet(name: string): { kind: string; type: string } {
  const type = (/\.([^.]{1,4})$/.exec(name)?.[1] ?? '').toUpperCase();
  const kinds = {
    pdf: 'PDF',
    word: 'DOCX DOCM DOTX',
    slides: 'PPTX PPTM PPSX',
    picture: 'JPG JPEG PNG WEBP HEIC TIF TIFF BMP AVIF',
    words: 'TXT MD ZIP VTT',
  };
  const kind = Object.entries(kinds).find(([, types]) => types.split(' ').includes(type));
  return { kind: kind?.[0] ?? 'code', type: type || 'TEXT' };
}

/** What is said about one folder. */
export function about(folder: SearchedFolder): string {
  if (!folder.there) return 'Not there now. What was read of it can still be found.';
  return `${count(folder.files, 'file')} can be found.`;
}

/** What the switch for photos says. */
export const aboutPhotos = ({ photos, unread }: SearchedFolder): string =>
  !photos && unread > 0
    ? `${count(unread, 'photo or scan', 'photos and scans')} in here. Each takes a few seconds.`
    : 'Whiteboards, screenshots and scanned pages.';

/** The way to a file from the folder that is searched. */
export const below = (folder: string, path: string): string =>
  path.startsWith(`${folder}\\`) ? path.slice(folder.length + 1) : lastPart(path);

export const nameOf = ({ path }: SearchedFolder): string => lastPart(path);

/** What is read aloud, and stands below the list, after something was added. */
export function added(names: readonly string[], refused: readonly { why: string }[]): string {
  const [first] = refused;
  const parts = [];
  if (names.length > 0) {
    parts.push(`${names.length > 3 ? count(names.length, 'folder') : list(names)} added.`);
  }
  if (first && refused.length === 1) parts.push(first.why);
  else if (first) parts.push(`${refused.length} could not be added. ${first.why}`);
  return parts.join(' ');
}

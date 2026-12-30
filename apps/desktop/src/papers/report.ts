import type { Report } from '../core/core';
import { list } from '../words';
import type { PaperJob } from './papers';

export interface Kept {
  name: string;
  words: string;
  /** From 0 to 1, or `null` where nothing can be compared. */
  share: number | null;
}

/** It is never called 100% while a word is missing, nor 0% while one is there. */
export function percent(part: number, whole: number): number {
  if (whole === 0 || part >= whole) return 100;
  return part <= 0 ? 0 : Math.min(99, Math.max(1, Math.round((part / whole) * 100)));
}

/** What is in the Word file, compared with the PDF. */
export function kept({ pages, words, pictures, tables }: Report): Kept[] {
  const share = ([before, now]: [number, number]) => (before === 0 ? 1 : Math.min(1, now / before));
  const count = ([before, now]: [number, number]) => `${now} of ${before}`;
  const all: Kept[] = [
    // More pages than before are no loss, but no "13 of 12" either.
    {
      name: 'Pages',
      words: pages[0] === pages[1] ? count(pages) : `${pages[1]}, the PDF has ${pages[0]}`,
      share: share(pages),
    },
    { name: 'Words', words: `${percent(words[1], words[0])}%`, share: share(words) },
  ];
  if (pictures[0] > 0)
    all.push({ name: 'Pictures', words: count(pictures), share: share(pictures) });
  // A PDF does not know its tables, so there is nothing to compare them with.
  if (tables > 0) all.push({ name: 'Tables', words: `${tables} in Word`, share: null });
  return all;
}

/** "Check page 6", "Check pages 6 and 9", "Check 14 pages". */
export function checkThem({ lookAt }: Report): string {
  if (lookAt.length > 3) return `Check ${lookAt.length} pages`;
  const pages = lookAt.map(({ page }) => String(page));
  return `Check ${pages.length === 1 ? 'page' : 'pages'} ${list(pages)}`;
}

/** Why somebody should look at this page. */
export function why({ missing }: Report['lookAt'][number]): string {
  if (missing === 0) return 'It looks different in Word. Compare the two.';
  return missing === 1
    ? '1 word is missing or changed in Word.'
    : `${missing} words are missing or changed in Word.`;
}

/** The report of a job that has one. */
export const reportOf = ({ state }: PaperJob): Report | null =>
  (state.is === 'done' && state.report) || null;

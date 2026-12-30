import type { ReadPage } from '../core/core';
import type { PaperJob } from './papers';

/** The words that were read, or nothing when this job was something else. */
export const readingOf = ({ state }: PaperJob): readonly ReadPage[] | null =>
  (state.is === 'done' && state.reading) || null;

/** One word, or a few, that belong together. */
export interface Piece {
  words: string;
  /** Tesseract was not sure of it. */
  unclear: boolean;
}

/** On paper a paragraph is cut into lines. Here it flows again. */
export function paragraphs({ lines }: ReadPage): Piece[][] {
  const all: Piece[][] = [];
  for (const { starts, pieces } of lines) {
    // Every second piece is unclear.
    const line = pieces
      .map((piece, i) => ({ words: piece.trim(), unclear: i % 2 === 1 }))
      .filter(({ words }) => words !== '');
    const last = all.at(-1);
    if (starts || !last) all.push(line);
    else last.push(...line);
  }
  return all.filter((paragraph) => paragraph.length > 0);
}

/** For the clipboard: the lines as they are on the paper, and nothing added to the words. */
export function asText(pages: readonly ReadPage[]): string {
  const end = '\r\n';
  return pages
    .map(({ lines }) =>
      lines
        .map(({ starts, pieces }, i) => (starts && i > 0 ? end : '') + pieces.join('') + end)
        .join(''),
    )
    .join(end);
}

export const hasUnclear = (pages: readonly ReadPage[]): boolean =>
  pages.some(({ lines }) => lines.some(({ pieces }) => pieces.length > 1));

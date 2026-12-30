import type { Sheet } from './papers';

const WORDS: Record<Exclude<Sheet['is'], 'photo'>, string> = {
  pdf: 'PDF',
  word: 'DOCX',
  excel: 'XLSX',
  powerpoint: 'PPTX',
};

/** A sheet with its type on it, like the ones in the workshop. The name beside it says the same. */
export function SheetTile({ is, name }: { is: Sheet['is'] | 'text'; name: string }) {
  const ending = name.split('.').pop()?.slice(0, 4).toUpperCase() ?? '';
  const word = is === 'photo' ? ending : is === 'text' ? 'TXT' : WORDS[is];
  return (
    <i className={`tile ${is === 'photo' ? 'picture' : is}`} aria-hidden="true">
      {word}
    </i>
  );
}

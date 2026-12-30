import { memo, useRef } from 'react';
import type { ReadPage } from '../core/core';
import { hasUnclear, type Piece, paragraphs } from './reading';

/** The words of a scan. What Tesseract was not sure of is marked, so that nobody has to trust it. */
export const ReadingText = memo(function ReadingText({ pages }: { pages: readonly ReadPage[] }) {
  const text = useRef<HTMLDivElement>(null);
  const last = useRef(-1);
  const goOn = () => {
    const marks = text.current?.querySelectorAll('mark') ?? [];
    marks[last.current]?.classList.remove('here');
    last.current = (last.current + 1) % marks.length;
    const mark = marks[last.current];
    mark?.classList.add('here');
    mark?.scrollIntoView({ block: 'center' });
  };
  return (
    <>
      {hasUnclear(pages) && (
        <button type="button" className="link more" onClick={goOn}>
          Next unclear word
        </button>
      )}
      <div className="reading" ref={text}>
        {pages.map((page, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: pages never change their places
          <section key={i} aria-label={`Page ${i + 1}`}>
            {pages.length > 1 && <h3>Page {i + 1}</h3>}
            {page.lines.length === 0 && <p>There are no words on this page.</p>}
            {paragraphs(page).map((pieces, k) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: neither do paragraphs
              <p key={k}>{pieces.map(Words)}</p>
            ))}
          </section>
        ))}
      </div>
    </>
  );
});

const Words = ({ words, unclear }: Piece, i: number) =>
  unclear ? (
    <span key={i}>
      <mark>
        {words}
        <span className="for-ears"> (unclear)</span>
      </mark>{' '}
    </span>
  ) : (
    `${words} `
  );

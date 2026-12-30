import { useEffect, useState } from 'react';
import { Panel } from '../panel/Panel';
import type { PaperJob } from './papers';
import { reportOf, why } from './report';
import type { Papers } from './usePapers';

/** Sharp enough to read it in the panel. */
const DPI = 100;

/** One page of the PDF that somebody should compare with the Word file, and why. */
export function CheckPage({ job, at, papers }: { job: PaperJob; at: number; papers: Papers }) {
  const { core, does } = papers;
  const pages = reportOf(job)?.lookAt ?? [];
  const look = pages[at];
  const path = job.of[0]?.file.path ?? '';
  const page = look?.page ?? 1;
  /** `null` while it is drawn, and empty when it cannot be. */
  const [picture, setPicture] = useState<{ page: number; src: string } | null>(null);
  useEffect(() => {
    let isOver = false;
    void core.drawPages(path, page - 1, 1, DPI).then(([src = '']) => {
      if (!isOver) setPicture({ page, src });
    });
    return () => {
      isOver = true;
    };
  }, [core, path, page]);
  if (!look) return null;

  const next = pages[at + 1];
  const shown = picture?.page === page ? picture.src : null;
  return (
    <Panel
      view="check-page"
      title={`Page ${page} of your PDF`}
      intro={why(look)}
      onClose={() => does.check(null)}
      action={
        <>
          {next && (
            <button type="button" className="soft" onClick={() => does.check(null)}>
              Back
            </button>
          )}
          <button
            type="button"
            className="main"
            onClick={() => (next ? does.check({ job: job.key, at: at + 1 }) : does.seen(job.key))}
          >
            {next ? `Next, page ${next.page}` : 'Back to the report'}
          </button>
        </>
      }
    >
      {look.words.length > 0 && (
        <p className="missing">
          Look for{' '}
          {look.words.map((word, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: the same word can be missing twice
            <span key={i}>
              <mark>{word}</mark>{' '}
            </span>
          ))}
          {look.missing > look.words.length && 'and others.'}
        </p>
      )}
      <div className="proof-page" aria-busy={shown === null}>
        {shown && <img src={shown} alt={`Page ${page} of ${job.of[0]?.file.name}`} />}
        {shown === '' && <p>This page cannot be shown here. Open the PDF to see it.</p>}
      </div>
    </Panel>
  );
}

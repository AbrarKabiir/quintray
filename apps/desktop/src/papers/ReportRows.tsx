import type { Report } from '../core/core';
import { kept } from './report';

/** What was kept, as bars. The words beside them say the same. */
export function ReportRows({ report }: { report: Report }) {
  return (
    <>
      <ul className="report" aria-label="What was kept">
        {kept(report).map(({ name, words, share }) => (
          <li key={name} className={share !== null && share < 1 ? 'less' : undefined}>
            <strong>{name}</strong>
            <span>{words}</span>
            {share !== null && (
              <div className="bar" aria-hidden="true">
                <i style={{ transform: `scaleX(${share})` }} />
              </div>
            )}
          </li>
        ))}
      </ul>
      <p className="promise">
        Word had to guess what is a paragraph and what is a table, so read it once.
      </p>
    </>
  );
}

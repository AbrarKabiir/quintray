import { FileName } from '../convert/FileName';
import { works } from '../jobs';
import { lastPart } from '../words';
import { hasShare, jobName, jobText, nextButton, type PaperJob, type Sheet } from './papers';
import { checkThem, reportOf } from './report';
import { SheetTile } from './SheetTile';
import type { Papers } from './usePapers';

interface Props {
  job: PaperJob;
  papers: Papers;
  /** Then there is room for its whole report under it. */
  alone: boolean;
  onEngine: () => void;
}

/** What the new file is, by its name. A folder holds pictures or PDFs. */
function kindOf({ state, wanted, of }: PaperJob): Sheet['is'] | 'text' {
  if (state.is !== 'done') return of[0]?.is ?? 'pdf';
  const ending = /\.(\w+)$/.exec(lastPart(state.path))?.[1]?.toLowerCase();
  if (ending === 'docx') return 'word';
  if (ending === 'txt') return 'text';
  return wanted === 'pictures' ? 'photo' : 'pdf';
}

export function JobRow({ job, papers, alone, onEngine }: Props) {
  const { state, stopping } = job;
  const name = jobName(job);
  const report = reportOf(job);
  const notes = state.is === 'done' && !(report && alone) ? state.notes : [];
  const running = works(job) && state.is !== 'queued';
  return (
    <li className={state.is}>
      <SheetTile is={kindOf(job)} name={kindOf(job) === 'photo' ? 'x.jpg' : name} />
      <div>
        <FileName name={name} />
        <small>
          {report && alone
            ? 'Compared with the PDF.'
            : state.is === 'done'
              ? state.proof
              : jobText(job)}
        </small>
        {notes.length > 0 && <small className="notes">{notes.join(' ')}</small>}
      </div>
      <Action {...{ job, papers, onEngine, name }} />
      {report && !alone && report.lookAt.length > 0 && (
        <button
          type="button"
          className="link look-at"
          onClick={() => papers.does.check({ job: job.key, at: 0 })}
        >
          {checkThem(report)}
        </button>
      )}
      {running && !stopping && hasShare(job) && (
        <Bar name={name} share={state.is === 'running' ? state.share : 1} />
      )}
      {state.is === 'failed' && state.log && (
        <details>
          <summary>Details</summary>
          <pre>{state.log}</pre>
        </details>
      )}
    </li>
  );
}

function Action({ job, papers, onEngine, name }: Omit<Props, 'alone'> & { name: string }) {
  const { key, state, stopping, of } = job;
  const { does } = papers;
  if (state.is === 'done') {
    return (
      <button
        type="button"
        className="link"
        aria-label={`Show ${name}`}
        onClick={() => does.show(state.path)}
      >
        Show
      </button>
    );
  }
  const next = nextButton(job);
  if (next) {
    const press = {
      again: () => papers.tryAgain(key),
      folder: () => void papers.saveElsewhere(),
      engine: onEngine,
      ask: () => does.ask(key),
      read: () => does.read(of),
    }[next.does];
    return (
      <button type="button" className="link" onClick={press}>
        {next.label}
      </button>
    );
  }
  if (!works(job)) return null;
  return (
    <button
      type="button"
      className="cross"
      aria-label={`Stop ${name}`}
      aria-disabled={stopping}
      onClick={() => !stopping && does.stop(key)}
    >
      ×
    </button>
  );
}

function Bar({ name, share }: { name: string; share: number }) {
  return (
    <div
      className="bar"
      role="progressbar"
      aria-label={`Working on ${name}`}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.floor(share * 100)}
    >
      <i style={{ transform: `scaleX(${share})` }} />
    </div>
  );
}

import { FileName } from '../convert/FileName';
import { works } from '../jobs';
import { Bar } from '../panel/Bar';
import { lastPart } from '../words';
import {
  type Desk,
  jobName,
  jobText,
  nextButton,
  type Parcel,
  type ParcelJob,
  parcelText,
  ready,
} from './share';
import type { Share } from './useShare';

/** A sheet with its type on it. The name beside it says the same. */
function Tile({ is, name }: { is: Parcel['is']; name: string }) {
  return (
    <i className={`tile ${is === 'photo' ? 'picture' : is}`} aria-hidden="true">
      {name.split('.').pop()?.slice(0, 4).toUpperCase()}
    </i>
  );
}

/** A file that waits for a limit. */
export function ParcelRow({ parcel, desk, does }: { parcel: Parcel; desk: Desk; does: Does }) {
  const { file, is, key } = parcel;
  return (
    <li>
      <Tile is={is} name={file.name} />
      <div>
        <FileName name={file.name} />
        <small>{parcelText(parcel, desk)}</small>
      </div>
      <button
        type="button"
        className="cross"
        aria-label={`Remove ${file.name}`}
        onClick={() => does.remove(key)}
      >
        ×
      </button>
    </li>
  );
}

type Does = Share['does'];
interface Props {
  job: ParcelJob;
  does: Does;
  /** Then the main button does what helps, and nobody needs it twice. */
  alone: boolean;
  onEngine: () => void;
}

/** A file on its way. */
export function JobRow({ job, does, alone, onEngine }: Props) {
  const { state, of, stopping } = job;
  const name = jobName(job);
  const running = works(job) && state.is !== 'queued';
  // The size stands above in large letters, with the reason.
  const isTold = alone && state.is === 'failed' && state.next === 'smallest';
  const notes = state.is === 'done' ? state.notes : [];
  return (
    <li className={ready(job) ? 'done' : isTold ? undefined : state.is}>
      <Tile is={of.is} name={name} />
      <div>
        <FileName name={name} />
        <small>
          {isTold
            ? 'Nothing was saved. Your original is safe.'
            : state.is === 'done'
              ? state.proof
              : jobText(job)}
        </small>
        {notes.length > 0 && <small className="notes">{notes.join(' ')}</small>}
      </div>
      {!isTold && <Action {...{ job, does, onEngine, name }} />}
      {running && !stopping && (
        <Bar label={`Working on ${name}`} share={state.is === 'running' ? state.share : 1} />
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

function Action({ job, does, onEngine, name }: Omit<Props, 'alone'> & { name: string }) {
  const { key, state, of, stopping } = job;
  const there = state.is === 'done' ? state.path : ready(job) ? of.file.path : null;
  if (there) {
    return (
      <button
        type="button"
        className="link"
        aria-label={`Show ${lastPart(there)}`}
        onClick={() => does.show(there)}
      >
        Show
      </button>
    );
  }
  const next = nextButton(job);
  if (next) {
    const press = {
      again: () => does.tryAgain(key),
      folder: () => void does.saveElsewhere(),
      engine: onEngine,
      smallest: () => does.smallest(key),
    }[next.does];
    return (
      <button
        type="button"
        className={next.does === 'smallest' ? 'link look-at' : 'link'}
        onClick={press}
      >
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

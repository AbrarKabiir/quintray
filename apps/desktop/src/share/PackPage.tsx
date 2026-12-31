import { useId } from 'react';
import { FileName } from '../convert/FileName';
import type { LeftOut } from '../core/core';
import { works } from '../jobs';
import { Bar } from '../panel/Bar';
import { Panel } from '../panel/Panel';
import { useSettling } from '../panel/useSettling';
import type { Season } from '../scene/seasons';
import { lastPart, size } from '../words';
import {
  asks,
  FIELDS,
  headline,
  jobText,
  mainAction,
  notYet,
  type Packing,
  type PackJob,
  packPhase,
  sketch,
  story,
  together,
  whyOut,
} from './pack';
import type { Pack } from './usePack';

interface Props {
  pack: Pack;
  packing: Packing;
  season: Season;
  folder: string | null;
  /** It was only a folder with photos. */
  onOneByOne: (root: string) => void;
  /** The way to the pattern of the name. */
  onRules: () => void;
}

/** So many names are enough to see that it is the right folder. */
const SHOWN = 300;

/** An assignment before it is packed, while, and after. */
export function PackPage({ pack, packing, season, folder, onOneByOne, onRules }: Props) {
  const { does, said } = pack;
  const { seen, root, putBack, job } = packing;
  const now = packPhase(packing);
  const title = headline(packing);
  const air = season === 'winter' ? 'the snow' : 'the breeze';
  const weight = job?.state.is === 'done' && job.state.bytes ? size(job.state.bytes) : '';
  const list = seen?.is === 'seen' ? seen : null;
  return (
    <Panel
      view="pack"
      title={title}
      aloud={said || [title, weight].filter(Boolean).join('. ')}
      intro={story(packing, air, folder)}
      action={<Buttons pack={pack} packing={packing} />}
    >
      {now === 'ready' && (
        <>
          <Name pack={pack} packing={packing} />
          {list && list.leftOut.length + putBack.length > 0 && (
            <>
              <h3>Stays at home</h3>
              <ul className="rows left">
                {putBack.map((path) => (
                  <li key={path}>
                    <div>
                      <FileName name={path} />
                      <small>Comes along, because you said so.</small>
                    </div>
                    <button
                      type="button"
                      className="link"
                      aria-label={`Leave out ${path}`}
                      onClick={() => does.leaveOut(path)}
                    >
                      Leave out
                    </button>
                  </li>
                ))}
                {list.leftOut.map((out) => (
                  <Out key={out.path} out={out} onPutBack={() => does.putBack(out.path)} />
                ))}
              </ul>
            </>
          )}
          {list && list.count > 0 && (
            <details className="along">
              <summary>{together(list)}</summary>
              <ul>
                {list.files.slice(0, SHOWN).map((path) => (
                  <li key={path}>{path}</li>
                ))}
              </ul>
              {list.count > SHOWN && (
                <small>And {(list.count - SHOWN).toLocaleString('en')} more.</small>
              )}
            </details>
          )}
          <div className="side-links">
            <button type="button" className="link" onClick={onRules}>
              Change the name pattern
            </button>
            <button type="button" className="link" onClick={() => onOneByOne(root)}>
              This is no assignment
            </button>
          </div>
        </>
      )}
      {weight && <p className="weight">{weight}</p>}
      {job && (
        <ul className="rows">
          <JobRow job={job} does={does} />
        </ul>
      )}
    </Panel>
  );
}

/** What the ZIP is called, in the pattern of the university. */
function Name({ pack, packing }: { pack: Pack; packing: Packing }) {
  const { words, pattern, places, place, does } = pack;
  const id = useId();
  const { name } = packing.named;
  const fields = asks(pattern);
  return (
    <>
      {fields.length > 0 && (
        <div className="name-parts">
          {fields.map((field) => (
            <label key={field}>
              {FIELDS[field]}
              <input
                type="text"
                className="field"
                autoComplete="off"
                spellCheck={false}
                maxLength={60}
                value={words[field]}
                onChange={(event) => does.write(field, event.target.value)}
              />
            </label>
          ))}
        </div>
      )}
      <p className={name ? 'zip-name' : 'zip-name sketch'}>{name ?? sketch(pattern, words)}.zip</p>
      <div className="options">
        <label htmlFor={id}>
          At most
          <select
            id={id}
            className="wide place"
            value={place}
            onChange={(event) => does.place(event.target.value)}
          >
            {places.map(({ name, bytes }) => (
              <option key={name} value={name}>
                {name}, {size(bytes ?? 0)}
              </option>
            ))}
            <option value="">Any size</option>
          </select>
        </label>
      </div>
    </>
  );
}

function Out({ out, onPutBack }: { out: LeftOut; onPutBack: () => void }) {
  return (
    <li>
      <div>
        <FileName name={out.path} />
        <small>{whyOut(out)}</small>
      </div>
      {out.mayReturn && (
        <button
          type="button"
          className="link"
          aria-label={`Put back ${out.path}`}
          onClick={onPutBack}
        >
          Put back
        </button>
      )}
    </li>
  );
}

function JobRow({ job, does }: { job: PackJob; does: Pack['does'] }) {
  const { state, stopping } = job;
  const name = state.is === 'done' ? lastPart(state.path) : `${job.name}.zip`;
  const next = state.is === 'failed' ? state.next : state.is === 'cancelled' ? 'again' : 'none';
  return (
    <li className={state.is}>
      <i className="tile zip" aria-hidden="true">
        ZIP
      </i>
      <div>
        <FileName name={name} />
        <small>{jobText(job)}</small>
        {state.is === 'done' && state.notes.length > 0 && (
          <small className="notes">{state.notes.join(' ')}</small>
        )}
      </div>
      {state.is === 'done' && (
        <button
          type="button"
          className="link"
          aria-label={`Show ${name}`}
          onClick={() => does.show(state.path)}
        >
          Show
        </button>
      )}
      {next === 'other-folder' && (
        <button type="button" className="link" onClick={() => void does.saveElsewhere()}>
          Save elsewhere
        </button>
      )}
      {(next === 'again' || next === 'other-format') && (
        <button type="button" className="link" onClick={does.tryAgain}>
          Try again
        </button>
      )}
      {works(job) && state.is !== 'queued' && !stopping && (
        <Bar label={`Packing ${name}`} share={state.is === 'running' ? state.share : 1} />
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

/** One button all the time, so it keeps the focus. */
function Buttons({ pack, packing }: { pack: Pack; packing: Packing }) {
  const { does } = pack;
  const { job } = packing;
  const now = packPhase(packing);
  const settling = useSettling(now === 'done');
  const waits = now === 'ready' ? notYet(packing) : '';
  // The name is looked at once more when it starts.
  const isListed = packing.seen?.is === 'seen' && packing.seen.count > 0;
  const stopping = now === 'busy' && job?.stopping === true;
  const isDone = job?.state.is === 'done';
  const label = {
    ready: mainAction(packing),
    busy: stopping ? 'Stopping' : 'Stop',
    done: isDone ? 'Send something else' : 'Back to the list',
  }[now];
  const press = (event: React.MouseEvent) => {
    // The second half of a double click was meant for what the button said before.
    if (event.detail > 1 || settling || stopping) return;
    if (now === 'ready') void (isListed && does.start());
    else if (now === 'busy') does.stop();
    else if (isDone) does.close();
    else does.back();
  };
  return (
    <div className="stack">
      {waits && (
        <p className="waits" id="waits">
          {waits}
        </p>
      )}
      <button
        type="button"
        className={now === 'busy' ? 'main stop' : 'main'}
        aria-disabled={settling || Boolean(waits) || stopping}
        aria-describedby={waits ? 'waits' : undefined}
        onClick={press}
      >
        {label}
      </button>
      {now !== 'busy' && (
        <button
          type="button"
          className="link"
          aria-disabled={settling}
          onClick={() => !settling && (isDone ? does.back() : does.close())}
        >
          {isDone ? 'Pack it again' : 'Leave it'}
        </button>
      )}
    </div>
  );
}

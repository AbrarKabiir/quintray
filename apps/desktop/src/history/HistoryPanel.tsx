import { useCallback, useEffect, useRef, useState } from 'react';
import { FileName } from '../convert/FileName';
import { Tile } from '../convert/Tile';
import type { Core, PastJob } from '../core/core';
import { formatOfName } from '../core/formats';
import { Panel } from '../panel/Panel';
import { lastPart } from '../words';
import { byDay, line } from './past';

interface Props {
  core: Core;
  /** The name of the tool behind it. */
  back: string;
  onBack: () => void;
}

const ENDED = ['done', 'failed', 'cancelled'];

export function HistoryPanel({ core, back, onBack }: Props) {
  const [jobs, setJobs] = useState<PastJob[] | null>(null);
  const read = useCallback(() => void core.history().then(setJobs), [core]);
  useEffect(read, [read]);
  useEffect(
    () =>
      core.onJobs((news) => {
        if (news.some(({ state }) => ENDED.includes(state.is))) read();
      }),
    [core, read],
  );
  const isEmpty = jobs?.length === 0;
  return (
    <Panel
      view="history"
      title={isEmpty ? 'Nothing yet' : 'Past jobs'}
      intro={
        isEmpty
          ? 'Every file you convert is listed here, with a way back to its folder.'
          : 'The list stays on this PC, like the files.'
      }
      onClose={onBack}
      action={
        <button type="button" className="main" onClick={onBack}>
          Back to {back}
        </button>
      }
    >
      {byDay(jobs ?? [], new Date()).map(({ day, jobs }) => (
        <section key={day}>
          <h3>{day}</h3>
          <ul className="rows">
            {jobs.map((job) => (
              <PastRow key={job.id} job={job} onShow={core.show} />
            ))}
          </ul>
        </section>
      ))}
      {jobs && jobs.length > 0 && <Forget onForget={() => void core.forgetHistory().then(read)} />}
    </Panel>
  );
}

function PastRow({ job, onShow }: { job: PastJob; onShow: (path: string) => void }) {
  const { end } = job;
  const path = end.is === 'done' ? end.path : job.input;
  const name = lastPart(path);
  return (
    <li className={end.is}>
      <Tile format={formatOfName(name)} />
      <div>
        <FileName name={name} />
        <small>{line(end)}</small>
      </div>
      {end.is === 'done' && end.there && (
        <button
          type="button"
          className="link"
          aria-label={`Show ${name}`}
          onClick={() => onShow(path)}
        >
          Show
        </button>
      )}
    </li>
  );
}

const focus = (button: HTMLElement | null) => button?.focus();

/** Asks once more, because this cannot be undone. */
function Forget({ onForget }: { onForget: () => void }) {
  const [sure, setSure] = useState(false);
  const cameBack = useRef(false);
  if (!sure) {
    return (
      <button
        type="button"
        className="link more"
        ref={cameBack.current ? focus : undefined}
        onClick={() => setSure(true)}
      >
        Forget this list
      </button>
    );
  }
  return (
    <div className="ask">
      <p>Only the list goes. Your files stay.</p>
      <button type="button" className="link" onClick={onForget}>
        Forget it
      </button>
      <button
        type="button"
        className="link"
        ref={focus}
        onClick={() => {
          cameBack.current = true;
          setSure(false);
        }}
      >
        Keep it
      </button>
    </div>
  );
}

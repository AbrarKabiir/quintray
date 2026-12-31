import { Panel } from '../panel/Panel';
import { Switch } from '../panel/Switch';
import { useSettling } from '../panel/useSettling';
import type { Season } from '../scene/seasons';
import { Limits } from './Limits';
import { PackPage } from './PackPage';
import { JobRow, ParcelRow } from './ParcelRow';
import { headline, mainAction, nextButton, notYet, phase, story, weight } from './share';
import type { Share } from './useShare';

interface Props {
  share: Share;
  looking: number;
  season: Season;
  folder: string | null;
  onEngine: () => void;
  /** The way to the limits and the pattern of names. */
  onRules: () => void;
}

/** The post room: what a file may weigh, and what it weighs now. */
export function ShareRoom({ share, looking, season, folder, onEngine, onRules }: Props) {
  const { parcels, jobs, desk, does, pack } = share;
  if (pack.packing) {
    const { packing } = pack;
    return (
      <PackPage
        {...{ pack, packing, season, folder, onRules }}
        onOneByOne={(root) => void does.oneByOne(root)}
      />
    );
  }
  const now = phase(parcels, jobs);
  const title = headline(parcels, jobs, desk.aim);
  const air = season === 'winter' ? 'the snow' : 'the breeze';
  const heavy = weight(jobs);
  return (
    <Panel
      view="share"
      title={title}
      aloud={share.said || [title, heavy].filter(Boolean).join('. ')}
      intro={
        looking > 0
          ? `Looking at ${looking === 1 ? 'your file' : `${looking} files`}.`
          : story(desk, jobs, air, folder)
      }
      action={<Buttons share={share} />}
    >
      {now === 'empty' && (
        <>
          <div className="zone">
            <b>Drop files here</b>
            or press Ctrl V to paste
          </div>
          <button type="button" className="link more" onClick={() => void does.chooseAssignment()}>
            Pack an assignment
          </button>
        </>
      )}
      {now === 'ready' && (
        <>
          <Limits share={share} />
          {parcels.some(({ is }) => is !== 'pdf') && (
            <Switch
              name="Take out where it was made"
              about="Also when, and with which camera."
              on={desk.clean}
              onSwitch={does.clean}
            />
          )}
          <ul className="rows">
            {parcels.map((parcel) => (
              <ParcelRow key={parcel.key} {...{ parcel, desk, does }} />
            ))}
          </ul>
        </>
      )}
      {heavy && <p className="weight">{heavy}</p>}
      {(now === 'busy' || now === 'done') && (
        <ul className="rows">
          {jobs.map((job) => (
            <JobRow key={job.key} {...{ job, does, onEngine }} alone={jobs.length === 1} />
          ))}
        </ul>
      )}
      {share.note && <p className="left-out">{share.note}</p>}
      {now === 'ready' && (
        <div className="side-links">
          <button type="button" className="link" onClick={does.chooseFiles}>
            Add more files
          </button>
          <button type="button" className="link" onClick={onRules}>
            Change the limits
          </button>
        </div>
      )}
    </Panel>
  );
}

/** The main button names what will happen. It is one button all the time, so it keeps the focus. */
function Buttons({ share }: { share: Share }) {
  const { parcels, jobs, desk, does, wrong } = share;
  const now = phase(parcels, jobs);
  const settling = useSettling(now === 'done');
  const waits = now === 'ready' ? wrong || notYet(desk) : '';
  const [only] = jobs.length === 1 ? jobs : [];
  const next = now === 'done' && only ? nextButton(only) : null;
  const smallest = next?.does === 'smallest' ? next.label : '';
  const stopping = now === 'busy' && jobs.every(({ stopping }) => stopping);

  const label = {
    empty: 'Choose files',
    ready: mainAction(desk),
    busy: stopping ? 'Stopping' : jobs.length === 1 ? 'Stop' : 'Stop all',
    done: smallest || 'Send something else',
  }[now];
  const press = (event: React.MouseEvent) => {
    // The second half of a double click was meant for what the button said before.
    if (event.detail > 1 || settling || waits || stopping) return;
    if (now === 'empty') does.chooseFiles();
    else if (now === 'ready') does.start();
    else if (now === 'busy') does.stopAll();
    else if (smallest && only) does.smallest(only.key);
    else does.clear();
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
      {now === 'done' && (
        <button
          type="button"
          className="link"
          aria-disabled={settling}
          onClick={() => !settling && does.back()}
        >
          Choose another limit
        </button>
      )}
    </div>
  );
}

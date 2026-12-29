import { useEffect, useState } from 'react';
import { Panel } from '../panel/Panel';
import { Switch } from '../panel/Switch';
import type { Season } from '../scene/seasons';
import { FileRow } from './FileRow';
import { FormatSelect } from './FormatSelect';
import { canBeSmaller, groups, headline, mainAction, phase, stopAction, story } from './files';
import type { Converting } from './useConvert';

interface Props {
  convert: Converting;
  season: Season;
  /** Where new files go, or `null` for next to each original. */
  folder: string | null;
  onEngine: () => void;
}

export function Convert({ convert, season, folder, onEngine }: Props) {
  const { rows, does, looking } = convert;
  const title = headline(rows);
  return (
    <Panel
      view="convert"
      title={title}
      aloud={convert.said || title}
      intro={
        looking > 0
          ? `Looking at ${looking === 1 ? 'your file' : `${looking} files`}.`
          : story(rows, season, folder)
      }
      action={<Buttons convert={convert} />}
    >
      {rows.length === 0 && (
        <div className="zone">
          <b>Drop files here</b>
          or press Ctrl V to paste
        </div>
      )}
      {groups(rows).map(({ kind, name, targets, to }) => (
        <div className="group" key={kind}>
          <span aria-hidden="true">{name}</span>
          <FormatSelect
            label={name}
            targets={targets}
            to={to}
            onChoose={(chosen) => does.chooseAll(kind, chosen)}
          />
        </div>
      ))}
      {rows.length > 0 && (
        <ul className="rows">
          {rows.map((row) => (
            <FileRow
              key={row.key}
              row={row}
              does={does}
              onAgain={convert.tryAgain}
              onElsewhere={convert.saveElsewhere}
              onEngine={onEngine}
            />
          ))}
        </ul>
      )}
      {convert.leftOut && <p className="left-out">{convert.leftOut}</p>}
      {canBeSmaller(rows) && (
        <Switch
          name="Smallest file"
          about="Videos take longer, but need less space."
          on={convert.smallest}
          onSwitch={convert.setSmallest}
        />
      )}
      {rows.length > 0 && phase(rows) !== 'done' && (
        <button type="button" className="link more" onClick={does.chooseFiles}>
          Add more files
        </button>
      )}
    </Panel>
  );
}

/** The main button names what will happen. It is one button all the time, so it keeps the focus. */
function Buttons({ convert }: { convert: Converting }) {
  const { rows, does, busy } = convert;
  const now = phase(rows);
  const waiting = rows.some((row) => row.state.is === 'waiting');
  const stops = busy && !waiting;
  const settling = useSettling(now === 'done');

  const press = (event: React.MouseEvent) => {
    // The second half of a double click was meant for what the button said before.
    if (event.detail > 1 || settling) return;
    if (waiting) convert.startAll();
    else if (busy) does.stopAll();
    else if (now === 'done') does.clear();
    else does.chooseFiles();
  };
  return (
    <>
      {busy && waiting && (
        <button type="button" key="stop" className="soft" onClick={does.stopAll}>
          {stopAction(rows)}
        </button>
      )}
      <button
        type="button"
        key="main"
        className={stops ? 'main stop' : 'main'}
        aria-disabled={settling}
        onClick={press}
      >
        {mainAction(rows)}
      </button>
    </>
  );
}

/** For a moment after the work has ended, a click was still meant for "Stop". */
function useSettling(done: boolean): boolean {
  const [settled, setSettled] = useState(done);
  useEffect(() => {
    if (!done) return setSettled(false);
    const timer = setTimeout(() => setSettled(true), 400);
    return () => clearTimeout(timer);
  }, [done]);
  return done && !settled;
}

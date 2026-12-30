import { useState } from 'react';
import type { Core, EngineId } from '../core/core';
import { Panel } from '../panel/Panel';
import { ENGINES, list } from '../words';
import { missing, useEngines } from './useEngines';

interface Props {
  core: Core;
  onBack: () => void;
  /** Everything is there again. */
  onFound: () => void;
}

/** What a person can still do, if there is anything. */
function stillWorks(gone: readonly EngineId[]): string {
  const has = (...ids: EngineId[]) => !gone.some((id) => ids.includes(id));
  const papers = has('pdfium', 'qpdf');
  const [video, pictures] = [has('ffmpeg'), has('imagemagick')];
  if (video && pictures && papers) return 'Everything else still works.';
  if (!video && !pictures) {
    const nothing = 'Nothing can be converted until then.';
    return papers ? `${nothing} Most things with PDFs still work.` : nothing;
  }
  const those =
    video && pictures ? 'Photos, videos and sound' : video ? 'Videos and sound' : 'Pictures';
  return `${those} still work.${papers ? ' So do most things with PDFs.' : ''}`;
}

/** What to do when an engine is gone: what it is for, how to get it, and what works without it. */
export function EnginePanel({ core, onBack, onFound }: Props) {
  const { engines, look } = useEngines(core);
  const [tries, setTries] = useState(0);
  // Until they have been looked for, nothing is claimed.
  if (!engines) return <Panel view="engine" title="Looking for the engines" onClose={onBack} />;

  const gone = missing(engines);
  const names = list(gone.map((id) => ENGINES[id].name));
  const [first] = gone;
  const again = async () => {
    const found = await look();
    if (missing(found).length === 0) onFound();
    else setTries(tries + 1);
  };

  if (!first) {
    return (
      <Panel
        view="engine"
        title="Everything is there"
        intro="All engines start. Try your file again."
        onClose={onFound}
        action={
          <button type="button" className="main" onClick={onFound}>
            Back to your files
          </button>
        }
      />
    );
  }
  const one = gone.length === 1;
  const title = `${names} ${one ? 'is' : 'are'} missing`;
  return (
    <Panel
      view="engine"
      title={title}
      aloud={tries > 0 ? `Still not there. ${title}` : title}
      intro={
        `${tries > 0 ? 'Still not there. ' : ''}Quintray needs ${one ? 'it' : 'them'} for ` +
        `${list(gone.map((id) => ENGINES[id].makes))}. A virus scanner may have taken ` +
        `${one ? 'it' : 'them'} away.`
      }
      onClose={onBack}
      action={
        <>
          <button type="button" className="soft" onClick={onBack}>
            Back
          </button>
          <button type="button" className="main" onClick={again}>
            Look again
          </button>
        </>
      }
    >
      <ul className="plans">
        <li>
          To get {one ? 'it' : 'them'} back, install Quintray again. Your settings and your past
          jobs stay.
        </li>
        <li>{stillWorks(gone)}</li>
      </ul>
    </Panel>
  );
}

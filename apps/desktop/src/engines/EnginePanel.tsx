import { useState } from 'react';
import type { Core } from '../core/core';
import { Panel } from '../panel/Panel';
import { ENGINES } from '../words';
import { missing, useEngines } from './useEngines';

interface Props {
  core: Core;
  onBack: () => void;
  /** Everything is there again. */
  onFound: () => void;
}

/** What to do when an engine is gone: what it is for, how to get it, and what works without it. */
export function EnginePanel({ core, onBack, onFound }: Props) {
  const { engines, look } = useEngines(core);
  const [tries, setTries] = useState(0);
  // Until they have been looked for, nothing is claimed.
  if (!engines) return <Panel view="engine" title="Looking for the engines" onClose={onBack} />;

  const gone = missing(engines);
  const names = gone.map((id) => ENGINES[id].name).join(' and ');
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
        intro="Both engines start. Try your file again."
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
        `${gone.map((id) => ENGINES[id].makes).join(' and ')}. A virus scanner may have taken ` +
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
        <li>
          {one ? `${ENGINES[first].without} still work.` : 'Nothing can be converted until then.'}
        </li>
      </ul>
    </Panel>
  );
}

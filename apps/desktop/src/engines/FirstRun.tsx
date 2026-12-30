import type { Core } from '../core/core';
import { Panel } from '../panel/Panel';
import { EngineList } from './EngineList';
import { useEngines } from './useEngines';

interface Props {
  core: Core;
  onEngine: () => void;
  onStart: () => void;
}

/** The first page, seen once. One sentence, what was found, one button. No tour. */
export function FirstRun({ core, onEngine, onStart }: Props) {
  const { engines } = useEngines(core);
  return (
    <Panel
      view="first-run"
      title="Come in"
      intro="Quintray converts photos, videos and sound, and works with your documents. Your files never leave this PC."
      action={
        <button type="button" className="main" onClick={onStart}>
          Bring something in
        </button>
      }
    >
      <EngineList engines={engines} onEngine={onEngine} />
    </Panel>
  );
}

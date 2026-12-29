import type { Engines } from '../core/core';
import { ENGINES } from '../words';

interface Props {
  engines: Engines | null;
  /** Name each licence too. */
  licences?: boolean;
  onEngine: () => void;
}

export function EngineList({ engines, licences = false, onEngine }: Props) {
  return (
    <ul className="engines">
      {(['ffmpeg', 'imagemagick'] as const).map((id) => {
        const { name, makes, licence } = ENGINES[id];
        const version = engines?.list.find((engine) => engine.id === id)?.version;
        const isMissing = engines !== null && !version;
        return (
          <li key={id} className={isMissing ? 'failed' : 'done'}>
            <div>
              <strong>
                {name} {version}
              </strong>
              <small>
                {isMissing && 'Missing. '}
                {licences ? `For ${makes}. ${licence}` : `for ${makes}`}
              </small>
            </div>
            {isMissing ? (
              <button type="button" className="link" onClick={onEngine}>
                What to do
              </button>
            ) : (
              <span className="works">{version ? 'Works' : 'Looking'}</span>
            )}
          </li>
        );
      })}
      {engines?.chip && (
        <li className="done">
          <div>
            <strong>{engines.chip}</strong>
            <small>
              {licences ? 'Part of this PC. Makes videos faster.' : 'makes videos faster'}
            </small>
          </div>
          <span className="works">Works</span>
        </li>
      )}
    </ul>
  );
}

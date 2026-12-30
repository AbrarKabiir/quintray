import type { EngineId, Engines, OfficeFound } from '../core/core';
import { ENGINES } from '../words';

interface Props {
  engines: Engines | null;
  /** Name each licence too. */
  licences?: boolean;
  onEngine: () => void;
}

/** It is found and not started: that takes seconds, and could connect to Microsoft. */
function officeName({ word, excel, powerpoint, libre }: OfficeFound): string {
  if (word || excel || powerpoint) return 'Microsoft Office';
  return libre ? 'LibreOffice' : '';
}

export function EngineList({ engines, licences = false, onEngine }: Props) {
  return (
    <ul className="engines">
      {(Object.keys(ENGINES) as EngineId[]).map((id) => {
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
      {engines && !officeName(engines.office) && (
        <li>
          <div>
            <strong>Microsoft Office</strong>
            <small>
              {licences
                ? 'Not on this PC. Only it can turn a PDF into Word.'
                : 'not on this PC, only needed for Word files'}
            </small>
          </div>
        </li>
      )}
      {engines && officeName(engines.office) && (
        <li className="done">
          <div>
            <strong>{officeName(engines.office)}</strong>
            <small>
              {licences
                ? 'Part of this PC. For Word files and their PDFs.'
                : 'for Word files and their PDFs'}
            </small>
          </div>
          <span className="works">Found</span>
        </li>
      )}
    </ul>
  );
}

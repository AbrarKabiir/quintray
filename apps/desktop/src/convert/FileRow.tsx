import { memo } from 'react';
import type { Format } from '../core/core';
import { facts, nameOf } from '../core/formats';
import { lastPart } from '../words';
import { FileName } from './FileName';
import { FormatSelect } from './FormatSelect';
import { nextButton, type Row, rowText } from './files';
import type { Does } from './useConvert';

interface Props {
  row: Row;
  does: Does;
  onAgain: (key: number, to: Format) => void;
}

export const FileRow = memo(function FileRow({ row, does, onAgain }: Props) {
  const { file, state } = row;
  const from = facts(file.format);
  const isDone = state.is === 'done';
  // The new file may have a number behind its name, so its own name is shown.
  const name = isDone ? lastPart(state.path) : file.name;
  const working = state.is === 'running' || state.is === 'checking';
  return (
    <li className={state.is}>
      <i className={`tile ${facts(isDone ? row.to : file.format).kind}`} aria-hidden="true">
        {nameOf(isDone ? row.to : file.format)}
      </i>
      <div>
        <FileName name={name} />
        <small>{rowText(row)}</small>
      </div>
      <Actions row={row} name={name} does={does} onAgain={onAgain} />
      {/* Pictures are done before a bar would mean something, and their engine gives no number. */}
      {working && from.kind !== 'picture' && (
        <Bar name={name} share={state.is === 'running' ? state.share : 1} />
      )}
      {state.is === 'failed' && state.log && (
        <details>
          <summary>Details</summary>
          <pre>{state.log}</pre>
        </details>
      )}
    </li>
  );
});

function Actions({ row, name, does, onAgain }: Props & { name: string }) {
  const { key, job, state, to } = row;
  const next = nextButton(row);
  if (state.is === 'waiting') {
    return (
      <div className="does">
        <FormatSelect
          label={`Convert ${name} to`}
          targets={facts(row.file.format).targets}
          to={to}
          onChoose={(chosen) => does.choose(key, chosen)}
        />
        <button
          type="button"
          className="cross"
          aria-label={`Remove ${name}`}
          onClick={() => does.remove(key)}
        >
          ×
        </button>
      </div>
    );
  }
  if (state.is === 'done') {
    return (
      <button
        type="button"
        className="link"
        aria-label={`Show ${name}`}
        onClick={() => does.show(state.path)}
      >
        Show
      </button>
    );
  }
  if (next?.does === 'again') {
    return (
      <button type="button" className="link" onClick={() => onAgain(key, next.to ?? to)}>
        {next.label}
      </button>
    );
  }
  if (state.is === 'failed' || job === null) return null;
  return (
    <button
      type="button"
      className="cross"
      aria-label={`Stop ${name}`}
      onClick={() => does.stop(job)}
    >
      ×
    </button>
  );
}

function Bar({ name, share }: { name: string; share: number }) {
  return (
    <div
      className="bar"
      role="progressbar"
      aria-label={`Converting ${name}`}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.floor(share * 100)}
    >
      <i style={{ transform: `scaleX(${share})` }} />
    </div>
  );
}

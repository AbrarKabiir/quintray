import { useEffect, useRef, useState } from 'react';
import type { Limit } from '../core/core';
import type { LimitList } from '../share/useLimits';
import { blank, isBlank, limitsOf, type Row, rowsOf, type Wrong } from './places';

/** Nobody has written in this row, and nobody is about to. */
const isLeft = (row: Row) =>
  isBlank(row) && document.activeElement?.closest('li')?.dataset.row !== String(row.key);

const Alarm = ({ reason }: { reason: string }) => (
  <p id="wrong-limit" className="problem" role="alert">
    {reason} This is not saved yet.
  </p>
);

/** The places with their limits. A row is kept when the person leaves it. */
export function PlaceList({ list }: { list: LimitList }) {
  const { limits, save, reset } = list;
  const [rows, setRows] = useState(() => rowsOf(limits));
  const [wrong, setWrong] = useState<Wrong | null>(null);
  /** The list as it was before something was taken out of it. */
  const [before, setBefore] = useState<readonly Limit[] | null>(null);
  const now = useRef(rows);
  const added = useRef<HTMLInputElement>(null);
  const [fresh, setFresh] = useState(0);

  const show = (rows: Row[]) => {
    now.current = rows;
    setRows(rows);
  };
  const write = (key: number, part: Partial<Row>) =>
    show(now.current.map((row) => (row.key === key ? { ...row, ...part } : row)));

  const keep = async () => {
    const read = limitsOf(now.current);
    if (!('limits' in read)) return setWrong(read);
    const { limits: all } = read;
    // "15" becomes "15 MB", so that nobody has to guess what was understood.
    const tidy = rowsOf(all);
    show(
      now.current
        .filter((row) => !isLeft(row))
        .map((row) => (isBlank(row) ? row : { ...row, ...tidy.shift(), key: row.key })),
    );
    if (JSON.stringify(all) === JSON.stringify(limits)) return setWrong(null);
    const reason = await save(all);
    setWrong(reason ? { key: 0, reason } : null);
  };
  const takeOut = (key: number) => {
    const read = limitsOf(now.current);
    setBefore('limits' in read ? read.limits : limits);
    show(now.current.filter((row) => row.key !== key));
    void keep();
  };
  const all = async (how: Promise<string>, next: readonly Limit[] | null) => {
    const reason = await how;
    setWrong(reason ? { key: 0, reason } : null);
    if (!reason) setBefore(next);
    return !reason;
  };

  // A press takes the focus out of a row first. If a line came or went at that moment, the button
  // would move away from under the pointer, and the click would be lost.
  const isPressed = useRef(false);
  useEffect(() => {
    const press = ({ type }: PointerEvent) => {
      isPressed.current = type === 'pointerdown';
    };
    const events = ['pointerdown', 'pointerup', 'pointercancel'] as const;
    for (const event of events) window.addEventListener(event, press, true);
    return () => {
      for (const event of events) window.removeEventListener(event, press, true);
    };
  }, []);
  const left = () => {
    if (!isPressed.current) return void keep();
    window.addEventListener('pointerup', () => setTimeout(() => void last.current()), {
      once: true,
    });
  };

  // Another list came from outside: the built-in one, or the one from before.
  const own = useRef(limits);
  useEffect(() => {
    if (own.current === limits) return;
    own.current = limits;
    const read = limitsOf(now.current);
    const isShown = 'limits' in read && JSON.stringify(read.limits) === JSON.stringify(limits);
    if (isShown) return;
    now.current = rowsOf(limits);
    setRows(now.current);
  }, [limits]);

  useEffect(() => {
    if (fresh) added.current?.focus();
  }, [fresh]);

  // Esc and Ctrl K take the page away without leaving the row first.
  const last = useRef(keep);
  last.current = keep;
  useEffect(() => () => void last.current(), []);

  return (
    <>
      <ul className="takes">
        {rows.map(({ key, name, text }) => (
          <li
            key={key}
            data-row={key}
            onBlur={({ currentTarget, relatedTarget }) => {
              if (!currentTarget.contains(relatedTarget)) left();
            }}
          >
            <input
              ref={key === fresh ? added : undefined}
              type="text"
              className="field"
              autoComplete="off"
              spellCheck={false}
              maxLength={40}
              aria-label="Place"
              placeholder="Place"
              value={name}
              onChange={(event) => write(key, { name: event.target.value })}
              onKeyDown={(event) => event.key === 'Enter' && void keep()}
            />
            <input
              type="text"
              className="field"
              autoComplete="off"
              spellCheck={false}
              aria-label={`Limit of ${name || 'this place'}`}
              placeholder="10 MB"
              aria-invalid={wrong?.key === key}
              aria-describedby={wrong?.key === key ? 'wrong-limit' : undefined}
              value={text}
              onChange={(event) => write(key, { text: event.target.value })}
              onKeyDown={(event) => event.key === 'Enter' && void keep()}
            />
            <button
              type="button"
              className="cross"
              aria-label={`Take out ${name || 'this place'}`}
              onClick={() => takeOut(key)}
            >
              ×
            </button>
            {wrong?.key === key && <Alarm reason={wrong.reason} />}
          </li>
        ))}
      </ul>
      {wrong?.key === 0 && <Alarm reason={wrong.reason} />}
      <div className="side-links">
        <button
          type="button"
          className="link"
          onClick={() => {
            const row = blank();
            show([...now.current.filter((row) => !isBlank(row)), row]);
            setFresh(row.key);
          }}
        >
          Add a place
        </button>
        {before ? (
          <button type="button" className="link" onClick={() => void all(save([...before]), null)}>
            Undo
          </button>
        ) : (
          <button type="button" className="link" onClick={() => void all(reset(), limits)}>
            Back to the first list
          </button>
        )}
      </div>
    </>
  );
}

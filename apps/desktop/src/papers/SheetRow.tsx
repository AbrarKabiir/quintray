import { memo } from 'react';
import { FileName } from '../convert/FileName';
import { type Sheet, sheetText, takes, type Wanted } from './papers';
import { SheetTile } from './SheetTile';
import type { Papers } from './usePapers';

interface Props {
  sheet: Sheet;
  wanted: Wanted;
  does: Papers['does'];
  first: boolean;
  last: boolean;
}

/** These put several files into one, so their order counts. */
const IN_ORDER: readonly Wanted[] = ['join', 'album', 'read'];
export const inOrder = (wanted: Wanted): boolean => IN_ORDER.includes(wanted);

export const SheetRow = memo(
  function SheetRow({ sheet, wanted, does, first, last }: Props) {
    const { key, file } = sheet;
    const sorts = inOrder(wanted) && !(first && last);
    return (
      <li className={takes(wanted, sheet) ? undefined : 'aside'}>
        <SheetTile is={sheet.is} name={file.name} />
        <div>
          <FileName name={file.name} />
          <small>{sheetText(sheet, wanted)}</small>
        </div>
        <div className="does">
          {sorts && (
            <>
              <Arrow name={file.name} up off={first} onMove={() => does.move(key, -1)} />
              <Arrow name={file.name} off={last} onMove={() => does.move(key, 1)} />
            </>
          )}
          <button
            type="button"
            className="cross"
            aria-label={`Remove ${file.name}`}
            onClick={() => does.remove(key)}
          >
            ×
          </button>
        </div>
      </li>
    );
  },
  // `does` is made anew each time, and always does the same.
  (a, b) =>
    a.sheet === b.sheet && a.wanted === b.wanted && a.first === b.first && a.last === b.last,
);

interface ArrowProps {
  name: string;
  up?: boolean;
  off: boolean;
  onMove: () => void;
}

/** It stays in place at the end of the list, so the focus is not lost there. */
function Arrow({ name, up = false, off, onMove }: ArrowProps) {
  return (
    <button
      type="button"
      className="cross arrow"
      aria-label={`Move ${name} ${up ? 'up' : 'down'}`}
      aria-disabled={off}
      onClick={() => !off && onMove()}
    >
      {up ? '↑' : '↓'}
    </button>
  );
}

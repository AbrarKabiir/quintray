import {
  type KeyboardEvent,
  type MouseEvent,
  memo,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import type { Core } from '../core/core';
import {
  allPages,
  areOut,
  between,
  bring,
  type Chosen,
  isChanged,
  leaveOut,
  names,
  type Place,
  placeName,
  shift,
  turn,
} from './pages';
import type { Sheet } from './papers';
import { useDragSort } from './useDragSort';
import { usePictures } from './usePictures';

interface Props {
  core: Core;
  sheet: Sheet;
  places: readonly Place[];
  onPlace: (places: readonly Place[]) => void;
  /** Read aloud. */
  onSay: (words: string) => void;
}

/** The pages of one PDF side by side, like prints on a table. Choose some, then do something. */
export function PageGrid({ core, sheet, places, onPlace, onSay }: Props) {
  const list = useRef<HTMLDivElement>(null);
  const pictures = usePictures(core, sheet.key, sheet.file.path, list);
  const [chosen, setChosen] = useState<Chosen>(new Set());
  /** Where the keys are, and where a row of chosen pages began. */
  const [here, setHere] = useState(0);
  const start = useRef(0);
  const byKey = useRef(false);

  // The keys have moved on, so the focus and the list go with them.
  useLayoutEffect(() => {
    if (!byKey.current) return;
    byKey.current = false;
    list.current?.querySelector<HTMLElement>(`[data-page="${here}"]`)?.focus();
  });

  const choose = (pages: Chosen, page: number, isStart = true) => {
    setChosen(pages);
    setHere(page);
    if (isStart) start.current = page;
  };
  const toggled = (page: number) => {
    const next = new Set(chosen);
    if (!next.delete(page)) next.add(page);
    return next;
  };

  const place = (next: readonly Place[], words: string) => {
    onPlace(next);
    onSay(words);
  };
  const doTurn = () => {
    const next = turn(places, chosen);
    const [one] = next.filter(({ page }) => chosen.has(page));
    const how = chosen.size === 1 && one ? placeName(one, one.page) : `${names(chosen)}, turned`;
    place(next, one?.turn === 0 && chosen.size === 1 ? `${how}, upright` : how);
  };
  const doLeaveOut = () =>
    place(
      leaveOut(places, chosen),
      `${names(chosen)}, ${areOut(places, chosen) ? 'back in' : 'left out'}`,
    );
  const doMove = (by: -1 | 1, steps = 1) => {
    let next = places;
    for (let i = 0; i < steps; i++) next = shift(next, chosen, by);
    const at = next.findIndex(({ page }) => chosen.has(page));
    if (next.every((one, i) => one === places[i])) return;
    place(next, `${names(chosen)}, now number ${at + 1} of ${next.length}`);
  };

  const pull = useDragSort((from, to) => {
    const page = places[from]?.page;
    if (page === undefined) return;
    // Pulling one of the chosen pages pulls all of them.
    const those = chosen.has(page) ? chosen : new Set([page]);
    choose(those, page);
    onPlace(bring(places, those, to));
  });

  const click = (event: MouseEvent) => {
    const page = pageOf(event.target);
    if (page === null) return;
    if (event.shiftKey) {
      // `noSelection` has kept the focus away too.
      byKey.current = true;
      choose(between(places, start.current, page), page, false);
    } else if (event.ctrlKey) choose(toggled(page), page);
    // The same page once more lets go of it.
    else choose(chosen.size === 1 && chosen.has(page) ? new Set() : new Set([page]), page);
  };

  const press = (event: KeyboardEvent) => {
    const at = places.findIndex(({ page }) => page === here);
    const columns = columnsOf(event.currentTarget);
    const steps = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -columns, ArrowDown: columns }[
      event.key
    ];
    const does = () => {
      if (event.altKey) {
        if (!steps || chosen.size === 0) return false;
        byKey.current = true;
        doMove(steps < 0 ? -1 : 1, Math.abs(steps));
        return true;
      }
      const target = steps
        ? places[at + steps]
        : event.key === 'Home'
          ? places[0]
          : event.key === 'End'
            ? places.at(-1)
            : null;
      if (target) {
        byKey.current = true;
        const { page } = target;
        if (event.shiftKey) choose(between(places, start.current, page), page, false);
        // With Ctrl the keys walk on, and what is chosen stays.
        else if (event.ctrlKey) setHere(page);
        else choose(new Set([page]), page);
        return true;
      }
      // At the edge there is nothing further, and the list should not scroll instead.
      if (target === undefined) return true;
      if (event.key === ' ') choose(toggled(here), here);
      else if (event.key === 'a' && event.ctrlKey)
        setChosen(new Set(places.map(({ page }) => page)));
      else if (event.key === 'Escape' && chosen.size > 0) setChosen(new Set());
      else if (event.key === 'Delete' && chosen.size > 0) doLeaveOut();
      else return false;
      return true;
    };
    if (does()) event.preventDefault();
  };

  const none = chosen.size === 0;
  const act = (what: () => void) => () => !none && what();
  return (
    <div className="pages">
      <div className="hands" role="toolbar" aria-label="The chosen pages">
        <button type="button" className="hand" aria-disabled={none} onClick={act(doTurn)}>
          Turn
        </button>
        <button type="button" className="hand" aria-disabled={none} onClick={act(doLeaveOut)}>
          {areOut(places, chosen) ? 'Put back' : 'Leave out'}
        </button>
        <button
          type="button"
          className="hand"
          aria-label="Move earlier"
          aria-disabled={none}
          onClick={act(() => doMove(-1))}
        >
          ←
        </button>
        <button
          type="button"
          className="hand"
          aria-label="Move later"
          aria-disabled={none}
          onClick={act(() => doMove(1))}
        >
          →
        </button>
      </div>
      <div
        ref={list}
        className="prints"
        role="listbox"
        aria-label="Pages"
        aria-multiselectable="true"
        onPointerDown={pull}
        onMouseDown={noSelection}
        onClick={click}
        onKeyDown={press}
      >
        {places.map((one, i) => (
          <Print
            key={one.page}
            place={one}
            at={i}
            picture={pictures.get(one.page)}
            isChosen={chosen.has(one.page)}
            isHere={one.page === here}
          />
        ))}
      </div>
      {isChanged(places) && (
        <button
          type="button"
          className="link more"
          onClick={() => place(allPages(places.length), 'All pages are as they were')}
        >
          As it was
        </button>
      )}
    </div>
  );
}

/** With Shift, the browser would select the words of the panel, and swallow the next click. */
const noSelection = (event: MouseEvent) => event.shiftKey && event.preventDefault();

/** Three beside the house, and four when there is no room for it. The styles decide. */
const columnsOf = (list: Element) => getComputedStyle(list).gridTemplateColumns.split(' ').length;

function pageOf(target: EventTarget): number | null {
  const item = (target as Element).closest<HTMLElement>('[data-page]');
  return item ? Number(item.dataset.page) : null;
}

interface PrintProps {
  place: Place;
  at: number;
  picture: string | undefined;
  isChosen: boolean;
  isHere: boolean;
}

const Print = memo(function Print({ place, at, picture, isChosen, isHere }: PrintProps) {
  const { page, turn, out } = place;
  return (
    <div
      role="option"
      data-page={page}
      aria-selected={isChosen}
      aria-label={placeName(place, at)}
      tabIndex={isHere ? 0 : -1}
      className={out ? 'out' : undefined}
    >
      <span className="sheet" data-turn={turn}>
        {picture && <img src={picture} alt="" draggable={false} />}
      </span>
      <span className="number">{out ? `${page + 1}, left out` : page + 1}</span>
    </div>
  );
});

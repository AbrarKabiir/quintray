import { useLayoutEffect, useRef, useState } from 'react';
import type { Season } from '../scene/seasons';
import { type Command, commands, type Does, search } from './commands';

interface Props {
  season: Season;
  sound: boolean;
  onDo: (does: Does) => void;
  onClose: () => void;
}

const SHOWN = 6;
const id = (index: number) => `option-${index}`;

/** "Do something": type what you want instead of looking for it. */
export function Palette({ season, sound, onDo, onClose }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [typed, setTyped] = useState('');
  const [at, setAt] = useState(0);
  const hits = search(commands(season, sound), typed).slice(0, SHOWN);

  // Closing it, and not only taking it away, gives the focus back to where it was.
  useLayoutEffect(() => {
    const box = dialog.current;
    box?.showModal();
    return () => box?.close();
  }, []);

  // The field keeps the focus, so nobody else brings the chosen line into view.
  useLayoutEffect(() => {
    dialog.current?.querySelector(`#${id(at)}`)?.scrollIntoView({ block: 'nearest' });
  }, [at]);

  const take = (command: Command | undefined) => command && onDo(command.does);
  const keys = (event: React.KeyboardEvent) => {
    // Enter can also finish a word in a language that is typed in several steps.
    if (event.nativeEvent.isComposing) return;
    const step = { ArrowDown: 1, ArrowUp: hits.length - 1 }[event.key];
    if (step !== undefined) {
      event.preventDefault();
      setAt((now) => (now + step) % Math.max(1, hits.length));
    } else if (event.key === 'Enter') {
      event.preventDefault();
      take(hits[at]);
    }
  };

  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: Esc does the same as a click outside.
    <dialog
      ref={dialog}
      className="palette"
      aria-label="Do something"
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onClick={(event) => event.target === event.currentTarget && onClose()}
    >
      <input
        type="search"
        role="combobox"
        aria-label="What do you want to do?"
        aria-expanded={hits.length > 0}
        aria-controls="options"
        aria-activedescendant={hits.length > 0 ? id(at) : undefined}
        placeholder="Try “mkv to mp4” or “photos to png”"
        autoComplete="off"
        spellCheck={false}
        value={typed}
        onChange={(event) => {
          setTyped(event.target.value);
          setAt(0);
        }}
        onKeyDown={keys}
      />
      {/* The focus stays in the field. The arrow keys and the mouse choose here. */}
      <div role="listbox" id="options" className="options" aria-label="What Quintray can do">
        {hits.map((command, index) => (
          // biome-ignore lint/a11y/useKeyWithClickEvents: the field above has the keys.
          // biome-ignore lint/a11y/useFocusableInteractive: the field keeps the focus.
          <div
            key={command.name}
            id={id(index)}
            role="option"
            aria-selected={index === at}
            className="option"
            onClick={() => take(command)}
          >
            {command.name}
            <small>{command.side}</small>
          </div>
        ))}
      </div>
      <p className={hits.length > 0 ? 'for-ears' : 'nothing'} role="status">
        {hits.length > 0
          ? `${hits.length} ${hits.length === 1 ? 'match' : 'matches'}`
          : 'Nothing here does that. Try two types of file, like “heic to png”.'}
      </p>
    </dialog>
  );
}

import { useCallback, useEffect, useRef, useState } from 'react';
import { FileName } from '../convert/FileName';
import type { Language, NotSearched, SearchedFolder } from '../core/core';
import { Panel } from '../panel/Panel';
import { Switch } from '../panel/Switch';
import { about, aboutPhotos, below, nameOf } from './find';
import { IndexLine } from './IndexLine';
import type { Find } from './useFind';

/** Where Quintray looks, what it leaves out, and the way to forget all of it. */
export function FoldersPage({ find }: { find: Find }) {
  const { core, searched, note, problem, battery, does } = find;
  const [languages, setLanguages] = useState<Language[]>([]);
  useEffect(() => void core.languages().then(setLanguages), [core]);
  if (!searched) return null;
  const { folders, dayFirst, dayOrMonth, languages: chosen } = searched;
  const toggle = (code: string) =>
    does.photosIn(chosen.includes(code) ? chosen.filter((one) => one !== code) : [...chosen, code]);
  return (
    <Panel
      view="find-folders"
      title="Where Quintray looks"
      aloud={note || 'Where Quintray looks'}
      intro="In these folders and in everything below them. It only reads."
      onClose={does.toSearch}
      action={
        <button type="button" className="main" onClick={does.toSearch}>
          Back to searching
        </button>
      }
    >
      {problem && (
        <p className="problem" role="alert">
          {problem}
        </p>
      )}
      <IndexLine find={find} />
      <ul className="rows places-to-look">
        {folders.map((folder) => (
          <FolderRow key={folder.id} folder={folder} find={find} />
        ))}
      </ul>
      {note && <p className="left-out">{note}</p>}
      <div className="side-links">
        <button type="button" className="link" onClick={() => void does.chooseFolder()}>
          Add a folder
        </button>
        <button type="button" className="link" onClick={() => void does.chooseFiles()}>
          Add a chat or a file
        </button>
      </div>
      {dayOrMonth > 0 && (
        <fieldset>
          <legend>
            {dayOrMonth === 1 ? 'In one of your chats' : `In ${dayOrMonth} of your chats`}, 3/4 is
          </legend>
          <div className="side-by-side">
            {[true, false].map((yes) => (
              <label className="choice" key={String(yes)}>
                <input
                  type="radio"
                  name="day-first"
                  checked={dayFirst === yes}
                  onChange={() => void does.dayFirst(yes)}
                />
                {yes ? '3 April' : '4 March'}
              </label>
            ))}
          </div>
        </fieldset>
      )}
      {folders.some(({ photos }) => photos) && languages.length > 0 && (
        <fieldset>
          <legend>Photos and scans are written in</legend>
          <div className="side-by-side">
            {languages.map(({ code, name }) => (
              <label className="choice" key={code}>
                <input
                  type="checkbox"
                  checked={chosen.includes(code)}
                  // One at least, or there is nothing to look for.
                  disabled={chosen.length === 1 && chosen.includes(code)}
                  onChange={() => void toggle(code)}
                />
                {name}
              </label>
            ))}
          </div>
        </fieldset>
      )}
      <Switch
        name="Read on battery too"
        about="Otherwise reading waits for the plug."
        on={battery}
        onSwitch={does.battery}
      />
      <Forget onForget={() => void does.forget()} />
      <details className="along">
        <summary>How to export a chat</summary>
        <p>
          WhatsApp: open the chat on your phone, choose “Export chat” without media, and send the
          file to yourself. Teams: open the recording of the meeting and download its transcript.
        </p>
      </details>
    </Panel>
  );
}

function FolderRow({ folder, find }: { folder: SearchedFolder; find: Find }) {
  const { core, does } = find;
  const { id, path, photos, unread, leftOut } = folder;
  const name = nameOf(folder);
  const [out, setOut] = useState<NotSearched[] | null>(null);
  const read = useCallback(() => void core.notSearched(id).then(setOut), [core, id]);
  // While the list is open, it follows the index.
  const isOpen = useRef(false);
  useEffect(() => {
    if (leftOut > 0 && isOpen.current) read();
  }, [leftOut, read]);
  return (
    <li className={folder.there ? undefined : 'gone'}>
      <div title={path}>
        <FileName name={name} />
        <small>{about(folder)}</small>
      </div>
      <button
        type="button"
        className="link"
        aria-label={`Take out ${name}`}
        onClick={() => void does.remove(id)}
      >
        Take out
      </button>
      {(photos || unread > 0) && (
        <Switch
          name="Read photos and scans"
          about={aboutPhotos(folder)}
          on={photos}
          onSwitch={(yes) => void does.photos(id, yes)}
        />
      )}
      {leftOut > 0 && (
        <details
          onToggle={(event) => {
            isOpen.current = event.currentTarget.open;
            if (event.currentTarget.open) read();
          }}
        >
          <summary>{leftOut.toLocaleString('en')} left out</summary>
          <ul className="out">
            {out?.map((file) => (
              <li key={file.path}>
                <b>{below(path, file.path)}</b>
                <small>{file.why}</small>
              </li>
            ))}
          </ul>
        </details>
      )}
    </li>
  );
}

const focus = (button: HTMLElement | null) => button?.focus();

/** Asks once more, because reading everything again takes a while. */
function Forget({ onForget }: { onForget: () => void }) {
  const [sure, setSure] = useState(false);
  const cameBack = useRef(false);
  if (!sure) {
    return (
      <button
        type="button"
        className="link more"
        ref={cameBack.current ? focus : undefined}
        onClick={() => setSure(true)}
      >
        Forget everything
      </button>
    );
  }
  return (
    <div className="ask">
      <p>The list of words and folders goes. Your files stay.</p>
      <button type="button" className="link" onClick={onForget}>
        Forget everything
      </button>
      <button
        type="button"
        className="link"
        ref={focus}
        onClick={() => {
          cameBack.current = true;
          setSure(false);
        }}
      >
        Keep it
      </button>
    </div>
  );
}

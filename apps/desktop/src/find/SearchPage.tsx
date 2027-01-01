import { useEffect, useState } from 'react';
import { FileName } from '../convert/FileName';
import type { Answer, Hit, Sighting } from '../core/core';
import { Panel } from '../panel/Panel';
import { advice, capital, invitation, nothing, sheet } from './find';
import { IndexLine } from './IndexLine';
import type { Find } from './useFind';

const TITLE = 'Search everything you saved';

/** The field, and below it what was found. */
export function SearchPage({ find }: { find: Find }) {
  const { searched, news, asked, answer, aloud, note, problem, does } = find;
  return (
    <Panel
      view="find"
      title={TITLE}
      aloud={note || aloud || TITLE}
      {...(!answer && searched && { intro: invitation(searched, news) })}
    >
      <input
        type="search"
        className="field ask-for"
        aria-label="Search your files"
        placeholder="deadlock"
        autoComplete="off"
        spellCheck={false}
        value={asked}
        onChange={(event) => does.write(event.target.value)}
        onKeyDown={(event) => {
          const [hit] = answer?.hits ?? [];
          const [place] = hit?.places ?? [];
          // While a Bangla word is put together, Enter belongs to the keyboard.
          if (event.key !== 'Enter' || event.nativeEvent.isComposing || !hit || !place) return;
          event.preventDefault();
          does.see(hit, place.spot);
        }}
      />
      {problem && (
        <p className="problem" role="alert">
          {problem}
        </p>
      )}
      {note && <p className="left-out">{note}</p>}
      <IndexLine find={find} />
      {answer && answer.hits.length > 0 && (
        <ul className="rows hits">
          {answer.hits.map((hit) => (
            <HitRow key={hit.path} hit={hit} find={find} />
          ))}
        </ul>
      )}
      {answer && answer.hits.length === 0 && <Nothing answer={answer} find={find} />}
      <div className="side-links">
        {answer?.more && (
          <button type="button" className="link" onClick={does.more}>
            Show more files
          </button>
        )}
        <button type="button" className="link" onClick={does.toFolders}>
          Where Quintray looks
        </button>
      </div>
    </Panel>
  );
}

function HitRow({ hit, find }: { hit: Hit; find: Find }) {
  const { gone, does } = find;
  const [first, ...others] = hit.places;
  const [open, setOpen] = useState(false);
  // Another question has other places.
  useEffect(() => {
    if (hit) setOpen(false);
  }, [hit]);
  const { kind, type } = sheet(hit.name);
  const isGone = gone.has(hit.path);
  return (
    <li className={isGone ? 'failed' : undefined}>
      <i className={`tile ${kind}`} aria-hidden="true">
        {type}
      </i>
      <div title={hit.path}>
        <FileName name={hit.name} />
        <small>{isGone ? 'It is not there any more.' : first && capital(first.spot.words)}</small>
      </div>
      {!isGone && (
        <button
          type="button"
          className="link"
          aria-label={`Open ${hit.name}`}
          onClick={() => void does.open(hit.path)}
        >
          Open
        </button>
      )}
      {first && <Says place={first} onSee={() => does.see(hit, first.spot)} />}
      {open &&
        others.map((place) => (
          <div className="also" key={place.spot.key}>
            <small>{capital(place.spot.words)}</small>
            <Says place={place} onSee={() => does.see(hit, place.spot)} />
          </div>
        ))}
      {others.length > 0 && (
        <button
          type="button"
          className="link other-places"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          {open ? 'Only the best place' : `${others.length} more in this file`}
        </button>
      )}
    </li>
  );
}

/** The sentence, with the words marked. It leads to its page. */
function Says({ place, onSee }: { place: Sighting; onSee: () => void }) {
  return (
    <button type="button" className="says" onClick={onSee}>
      {place.said.map(({ text, marked }, i) =>
        // biome-ignore lint/suspicious/noArrayIndexKey: the parts of one sentence never move.
        marked ? <mark key={i}>{text}</mark> : <span key={i}>{text}</span>,
      )}
    </button>
  );
}

/** Nothing was found, and what could help. */
function Nothing({ answer, find }: { answer: Answer; find: Find }) {
  const { asked, news, does } = find;
  const instead =
    news.is === 'working'
      ? []
      : answer.instead
        ? [{ word: answer.instead, about: '' }]
        : answer.alone.map(({ word, files }) => ({
            word,
            about: files === 1 ? ' in 1 file' : ` in ${files.toLocaleString('en')} files`,
          }));
  return (
    <div className="nothing-says">
      <h3>{nothing(asked.trim())}</h3>
      <p>{advice(answer, news)}</p>
      {instead.map(({ word, about }) => (
        <button type="button" className="soft" key={word} onClick={() => does.write(word)}>
          {word}
          {about && <span>{about}</span>}
        </button>
      ))}
    </div>
  );
}

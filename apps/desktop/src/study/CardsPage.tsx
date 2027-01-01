import { useEffect, useState } from 'react';
import type { Card } from '../core/core';
import type { Parts } from './StudyRoom';
import { count } from './study';
import type { Study } from './useStudy';

/** All cards, to look for one and to change it. */
export function cardsPage(study: Study): Parts {
  const { cards, does, day } = study;
  const { list, asked } = cards;
  const all = list?.all ?? 0;
  return {
    title: list ? (all === 0 ? 'No cards yet' : count(all, 'card')) : 'Your cards',
    intro:
      all === 0
        ? 'You can write them, bring them from Anki, or make one from a page in Find.'
        : 'They are only on this PC. Quintray keeps a copy of yesterday.',
    ...(asked && list && { aloud: count(list.count, 'card') }),
    body: (
      <>
        {all > 0 && (
          <input
            type="search"
            className="field look-in-cards"
            aria-label="Search your cards"
            placeholder="A word or a tag"
            autoComplete="off"
            spellCheck={false}
            value={asked}
            onChange={(event) => cards.does.search(event.target.value)}
          />
        )}
        {cards.problem && (
          <p className="problem" role="alert">
            {cards.problem}
          </p>
        )}
        {cards.deleted !== null && (
          <p className="undo" role="status">
            The card is deleted.
            <button type="button" className="link" onClick={() => void cards.does.bringBack()}>
              Bring it back
            </button>
          </p>
        )}
        {list && list.cards.length > 0 && (
          <ul className="rows cards">
            {list.cards.map((card) => (
              <CardRow key={card.id} card={card} onEdit={() => cards.does.edit(card)} />
            ))}
          </ul>
        )}
        {list && all > 0 && list.count === 0 && (
          <p className="left-out">No card has these words. Tags count too, such as “os”.</p>
        )}
        {all === 0 && (
          <div className="zone">
            <b>Drop cards here</b>a text file from Anki, or one with a tab between question and
            answer
          </div>
        )}
        <div className="side-links">
          {list && list.count > list.cards.length && list.cards.length < 200 && (
            <button type="button" className="link" onClick={cards.does.more}>
              Show more cards
            </button>
          )}
          <button type="button" className="link" onClick={() => void does.chooseFiles()}>
            Bring cards in
          </button>
          {all > 0 && (
            <button type="button" className="link" onClick={() => void does.exportCards()}>
              Save all for Anki
            </button>
          )}
        </div>
        {day && all > 0 && <NewADay now={day.aim.newADay} onSet={(n) => void does.newADay(n)} />}
      </>
    ),
    action: (
      <button type="button" className="main" onClick={() => cards.does.begin()}>
        Make a card
      </button>
    ),
  };
}

function CardRow({ card, onEdit }: { card: Card; onEdit: () => void }) {
  const { front, back, tags } = card.words;
  return (
    <li>
      <div>
        <b>{front}</b>
        <small>{back}</small>
        {tags.length > 0 && <small className="tags">{tags.join(', ')}</small>}
      </div>
      <button type="button" className="link" aria-label={`Change ${front}`} onClick={onEdit}>
        Change
      </button>
    </li>
  );
}

/** How many new cards a day asks. It counts when the field is left, or with Enter. */
function NewADay({ now, onSet }: { now: number; onSet: (n: number) => void }) {
  const [text, setText] = useState(String(now));
  useEffect(() => setText(String(now)), [now]);
  const number = Number(text);
  const isWrong = !/^\d{1,3}$/.test(text.trim());
  const set = () => (isWrong ? setText(String(now)) : number !== now && onSet(number));
  return (
    <label className="new-a-day">
      <span>
        New cards a day
        <small>The others wait for the next one.</small>
      </span>
      <input
        type="text"
        inputMode="numeric"
        className="field"
        value={text}
        aria-invalid={isWrong}
        onChange={(event) => setText(event.target.value)}
        onFocus={(event) => event.target.select()}
        onBlur={set}
        onKeyDown={(event) => event.key === 'Enter' && set()}
      />
    </label>
  );
}

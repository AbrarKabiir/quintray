import { useEffect } from 'react';
import type { Card } from '../core/core';
import type { Parts } from './StudyRoom';
import { done, GRADES, headline, later, nextDeadline, story, usual } from './study';
import type { Study, Turned } from './useStudy';

/** The card that is asked now, or how the day has ended. */
export function todayPage(study: Study): Parts {
  const { day, dates, wall, turned, said, does, cards } = study;
  if (!day) {
    return {
      title: 'Your cards',
      action: study.problem && (
        <button type="button" className="main" onClick={does.tryAgain}>
          Try again
        </button>
      ),
    };
  }
  const { asks } = day;
  const notes = (
    <>
      {day.notice && <p className="problem">{day.notice}</p>}
      {day.clockIsBehind && (
        <p className="problem">
          You have answered cards at a later time than now. Is the clock of this PC right?
        </p>
      )}
    </>
  );
  if (asks) {
    const { card } = asks;
    return {
      title: headline(day),
      intro: story(day),
      aloud: turned
        ? `${spoken(turned)}${card.words.back}`
        : `${headline(day)}. ${card.words.front}`,
      body: (
        <>
          {notes}
          <DayLine done={day.answered} left={day.open} />
          <p className="question">{card.words.front}</p>
          {card.words.typed && !turned && (
            <input
              key={card.id}
              type="text"
              className="field own-answer"
              aria-label="Your answer"
              placeholder="Your answer"
              autoComplete="off"
              spellCheck={false}
              value={said}
              onChange={(event) => does.write(event.target.value)}
              onKeyDown={(event) => {
                if (event.key !== 'Enter' || event.nativeEvent.isComposing || event.repeat) return;
                event.preventDefault();
                void does.turn();
              }}
            />
          )}
          {turned && (
            <>
              <Verdict said={turned.said} right={turned.right} />
              <Working card={card} />
              {card.from && (
                <button
                  type="button"
                  className="link more from-page"
                  onClick={() => void does.toPage(card)}
                >
                  {[card.from.name, card.from.place].filter(Boolean).join(', ')}
                </button>
              )}
            </>
          )}
          {!turned && day.answered > 0 && (
            <button type="button" className="link more" onClick={() => void does.takeBack()}>
              Take the last answer back
            </button>
          )}
        </>
      ),
      action: turned ? (
        <Grades key={card.id} days={asks.days} usual={usual(turned.right)} study={study} />
      ) : (
        <button
          type="button"
          className="main"
          onClick={(event) => event.detail < 2 && void does.turn()}
        >
          {card.words.typed && said.trim() ? 'Check it' : 'Show the answer'}
        </button>
      ),
    };
  }
  if (day.all === 0) {
    return {
      title: headline(day),
      intro: 'Write down what you want to remember. Each card comes back before you forget it.',
      body: (
        <>
          {notes}
          <div className="zone">
            <b>Drop cards here</b>a text file from Anki, or one with a tab between question and
            answer
          </div>
          <div className="side-links">
            <button type="button" className="link" onClick={() => void does.chooseFiles()}>
              Choose a file with cards
            </button>
          </div>
        </>
      ),
      action: (
        <button type="button" className="main" onClick={() => does.want('new-card')}>
          Make a card
        </button>
      ),
    };
  }
  const deadline = nextDeadline(dates, wall);
  return {
    title: headline(day),
    intro: done(day),
    body: (
      <>
        {notes}
        {day.answered > 0 && <DayLine done={day.answered} left={0} />}
        {deadline && <p className="quote">{deadline}</p>}
        {day.answered > 0 && (
          <div className="side-links">
            <button type="button" className="link" onClick={() => void does.takeBack()}>
              Take the last answer back
            </button>
            <button type="button" className="link" onClick={() => cards.does.begin()}>
              Make a card
            </button>
          </div>
        )}
      </>
    ),
    action:
      day.answered > 0 ? (
        <button type="button" className="main" onClick={() => void does.onceMore()}>
          Go through them once more
        </button>
      ) : (
        <button type="button" className="main" onClick={() => cards.does.begin()}>
          Make a card
        </button>
      ),
  };
}

const spoken = ({ right }: Turned) => (right === null ? '' : right ? 'Right. ' : 'Not right. ');

/** More than that would be too thin to count. */
const MOST = 24;

/** One stroke for each card of the day. The title says the same in words. */
export function DayLine({ done, left }: { done: number; left: number }) {
  const all = done + left;
  if (all <= MOST) {
    return (
      <div className="day" aria-hidden="true">
        {Array.from({ length: all }, (_, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: they never move
          <i key={i} className={i < done ? 'done' : undefined} />
        ))}
      </div>
    );
  }
  return (
    <div className="day" aria-hidden="true">
      <i className="done" style={{ flexGrow: done }} />
      <i style={{ flexGrow: left }} />
    </div>
  );
}

/** Whether a typed answer is right. Nothing for a card that is only turned over. */
export function Verdict({ said, right }: { said: string; right: boolean | null }) {
  if (right === null) return null;
  if (right) return <p className="verdict right">Right, {said}</p>;
  return said ? <p className="verdict wrong">Not {said}</p> : null;
}

/** The answer in large letters, and the way to it. */
export function Working({ card }: { card: Card }) {
  const { back, working } = card.words;
  return (
    <div className="work">
      <p className="answer">{back}</p>
      {working && <p>{working}</p>}
    </div>
  );
}

/** How well it was known. Each button says when the card comes back, and has its number as a key. */
function Grades({ days, usual, study }: { days: number[]; usual: number; study: Study }) {
  const { grade } = study.does;
  const press = (event: React.MouseEvent, which: (typeof GRADES)[number][0]) => {
    // The second half of a double click was meant for "Show the answer".
    if (event.detail < 2) void grade(which);
  };
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      const which = GRADES.find(([number]) => String(number) === event.key)?.[0];
      if (!which || event.repeat || event.ctrlKey || event.altKey || event.metaKey) return;
      if (document.querySelector('dialog[open]')) return;
      // The next card may have a field, and this number is no part of its answer.
      event.preventDefault();
      void grade(which);
    };
    window.addEventListener('keydown', press);
    return () => window.removeEventListener('keydown', press);
  }, [grade]);
  return (
    <fieldset className="grades">
      <legend className="for-ears">How well did you know it?</legend>
      {GRADES.map(([number, name], i) => (
        <button
          type="button"
          key={number}
          className={number === usual ? 'main' : 'soft'}
          aria-keyshortcuts={String(number)}
          onClick={(event) => press(event, number)}
        >
          {name}
          <small>{later(days[i] ?? 0)}</small>
        </button>
      ))}
    </fieldset>
  );
}

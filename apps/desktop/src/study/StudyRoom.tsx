import { useEffect } from 'react';
import { FoundPage } from '../find/FoundPage';
import { Panel } from '../panel/Panel';
import { CardForm } from './CardForm';
import { cardsPage } from './CardsPage';
import { deadlinesPage } from './DeadlinesPage';
import { OnceMore } from './OnceMore';
import { practisePage } from './PractisePage';
import { todayPage } from './TodayPage';
import type { Study, StudyPage } from './useStudy';

/** What a page of the attic gives to the panel. */
export interface Parts {
  title: string;
  intro?: string;
  aloud?: string;
  body?: React.ReactNode;
  action?: React.ReactNode;
}

const PAGES: Record<StudyPage, { name: string; parts: (study: Study) => Parts }> = {
  today: { name: 'Today', parts: todayPage },
  cards: { name: 'Cards', parts: cardsPage },
  practise: { name: 'Practise', parts: practisePage },
  deadlines: { name: 'Deadlines', parts: deadlinesPage },
};

/** The attic. Its four trays stay where they are, and the page below them changes. */
export function StudyRoom({ study }: { study: Study }) {
  const { page, note, problem, does, shown, again, cards } = study;
  const { tryAgain } = does;
  // Whoever comes back to this room after a while may find a new day.
  useEffect(() => void tryAgain(), [tryAgain]);
  if (shown) {
    const find = { ...study, gone: NOTHING, does: { back: does.fromPage, open: does.openPage } };
    return <FoundPage find={find} shown={shown} />;
  }
  if (cards.draft) return <CardForm key={cards.draft.id} study={study} draft={cards.draft} />;
  if (again) return <OnceMore study={study} again={again} />;
  const { title, intro, aloud, body, action } = PAGES[page].parts(study);
  return (
    <Panel
      view="study"
      title={title}
      aloud={note || aloud || title}
      {...(intro && { intro })}
      action={action}
    >
      <fieldset className="offers trays">
        <legend className="for-ears">In the attic</legend>
        {Object.entries(PAGES).map(([id, { name }]) => (
          <label key={id}>
            <input
              type="radio"
              name="tray"
              checked={id === page}
              onChange={() => does.go(id as StudyPage)}
            />
            <span>{name}</span>
          </label>
        ))}
      </fieldset>
      {problem && (
        <p className="problem" role="alert">
          {problem}
        </p>
      )}
      {body}
      {note && <p className="left-out">{note}</p>}
    </Panel>
  );
}

const NOTHING: ReadonlySet<string> = new Set();

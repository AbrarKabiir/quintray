import { useEffect, useRef } from 'react';
import { Panel } from '../panel/Panel';
import { Switch } from '../panel/Switch';
import type { Draft } from './useCards';
import type { Study } from './useStudy';

/** One card on paper: the question, the answer, and what helps to find it again. */
export function CardForm({ study, draft }: { study: Study; draft: Draft }) {
  const { cards, does } = study;
  const { write, leave, save, remove } = cards.does;
  const { id, place } = draft;
  const first = useRef<HTMLTextAreaElement>(null);
  useEffect(() => first.current?.focus(), []);
  const lacks =
    draft.front.trim() === ''
      ? 'It needs a question.'
      : draft.back.trim() === ''
        ? 'It needs an answer.'
        : '';
  const keep = async (next: boolean) => {
    if (lacks || !(await save())) return;
    // The next one is mostly about the same course.
    if (next) cards.does.begin({ tags: draft.tags });
  };
  const title = id === null ? 'A new card' : 'Change this card';
  return (
    <Panel
      view="study-card"
      title={title}
      {...(place && {
        intro: `From ${[place.name, place.words].filter(Boolean).join(', ')}. The card keeps the way back.`,
      })}
      onClose={leave}
      action={
        <>
          <button type="button" className="soft" onClick={leave}>
            Back
          </button>
          <button
            type="button"
            className="main"
            aria-disabled={lacks !== ''}
            aria-describedby={lacks ? 'waits' : undefined}
            onClick={(event) => event.detail < 2 && void keep(false)}
          >
            Keep this card
          </button>
        </>
      }
    >
      <form
        className="card-form"
        onSubmit={(event) => event.preventDefault()}
        onKeyDown={(event) => {
          // Enter is a new line here, and with Ctrl it is the next card.
          if (event.key !== 'Enter' || !event.ctrlKey || event.repeat) return;
          event.preventDefault();
          void keep(id === null);
        }}
      >
        <label>
          Question
          <textarea
            ref={first}
            className="field"
            rows={2}
            value={draft.front}
            onChange={(event) => write({ front: event.target.value })}
          />
        </label>
        <label>
          Answer
          <textarea
            className="field"
            rows={2}
            value={draft.back}
            onChange={(event) => write({ back: event.target.value })}
          />
        </label>
        <label>
          How to get there, if it helps
          <textarea
            className="field"
            rows={2}
            value={draft.working}
            onChange={(event) => write({ working: event.target.value })}
          />
        </label>
        <label>
          Tags
          <input
            type="text"
            className="field"
            placeholder="os, exam"
            autoComplete="off"
            value={draft.tags}
            onChange={(event) => write({ tags: event.target.value })}
          />
        </label>
        <Switch
          name="Type the answer"
          about="Quintray compares it. Spaces and capitals do not matter."
          on={draft.typed}
          onSwitch={(typed) => write({ typed })}
        />
      </form>
      {cards.problem && (
        <p className="problem" role="alert">
          {cards.problem}
        </p>
      )}
      {lacks && (
        <p className="waits" id="waits">
          {lacks}
        </p>
      )}
      {id !== null && (
        <button
          type="button"
          className="link more"
          onClick={() => {
            does.go('cards');
            void remove(id);
          }}
        >
          Delete this card
        </button>
      )}
    </Panel>
  );
}

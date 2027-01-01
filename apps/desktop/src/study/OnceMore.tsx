import { Panel } from '../panel/Panel';
import { DayLine, Working } from './TodayPage';
import type { Again, Study } from './useStudy';

/** The cards of today once more. Nothing is written down, so nobody can do anything wrong here. */
export function OnceMore({ study, again }: { study: Study; again: Again }) {
  const { cards, at, turned } = again;
  const { goOn, enough } = study.does;
  const card = cards[at];
  if (!card) return null;
  const title = cards.length === 1 ? 'Once more' : `Once more, ${at + 1} of ${cards.length}`;
  const isLast = at + 1 === cards.length;
  return (
    <Panel
      view="study-again"
      title={title}
      aloud={turned ? card.words.back : `${title}. ${card.words.front}`}
      intro="Only to look at. They come back on the same day as before."
      onClose={enough}
      action={
        <>
          <button type="button" className="soft" onClick={enough}>
            Enough
          </button>
          <button type="button" className="main" onClick={goOn}>
            {turned ? (isLast ? 'Done' : 'Next card') : 'Show the answer'}
          </button>
        </>
      }
    >
      <DayLine done={at + (turned ? 1 : 0)} left={cards.length - at - (turned ? 1 : 0)} />
      <p className="question">{card.words.front}</p>
      {turned && <Working card={card} />}
    </Panel>
  );
}

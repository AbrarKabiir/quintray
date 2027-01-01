import type { Parts } from './StudyRoom';
import { Verdict } from './TodayPage';
import { TOPICS } from './usePractice';
import type { Study } from './useStudy';

/** Questions without end, each with the steps that lead to its answer. */
export function practisePage(study: Study): Parts {
  const { topic, exercise, said, checked, score, problem, does } = study.practice;
  const title =
    score.all === 0 ? 'Practise as long as you like' : `${score.right} of ${score.all} right`;
  return {
    title,
    intro: 'Quintray makes up the questions. One that goes wrong becomes a card.',
    ...(checked
      ? { aloud: `${checked.right ? 'Right' : 'Not right'}. It is ${checked.answer}` }
      : exercise && { aloud: `${exercise.question} ${exercise.form}` }),
    body: (
      <>
        <fieldset className="offers topics">
          <legend className="for-ears">What to practise</legend>
          {TOPICS.map(([id, name]) => (
            <label key={id}>
              <input
                type="radio"
                name="topic"
                checked={id === topic}
                onChange={() => does.choose(id)}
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
        {exercise && (
          <>
            <p className="question">{exercise.question}</p>
            {!checked && (
              <label className="answer-line">
                {exercise.form}
                <input
                  key={exercise.seed}
                  type="text"
                  className="field own-answer"
                  autoComplete="off"
                  spellCheck={false}
                  value={said}
                  onChange={(event) => does.write(event.target.value)}
                  onKeyDown={(event) => {
                    if (event.key !== 'Enter' || event.repeat) return;
                    event.preventDefault();
                    does.check();
                  }}
                />
              </label>
            )}
            {checked && <Verdict said={said.trim()} right={checked.right} />}
            {checked && (
              <div className="work">
                <p className="answer">{checked.answer}</p>
                <ol className="steps">
                  {checked.working.map((step) => (
                    <li key={step}>{step}</li>
                  ))}
                </ol>
              </div>
            )}
            {checked?.kept !== undefined && checked.kept !== null && (
              <p className="left-out">
                {checked.kept
                  ? 'This question is a card now, with these steps.'
                  : 'There is a card for this question, and it comes back today.'}
              </p>
            )}
          </>
        )}
      </>
    ),
    action: (
      // With a new key it is another button, and the focus goes on to the field of the next question.
      <button
        key={checked ? 'next' : 'check'}
        type="button"
        className="main"
        onClick={(event) => {
          if (event.detail > 1) return;
          if (checked || !exercise) does.next();
          else does.check();
        }}
      >
        {checked ? 'Next question' : said.trim() ? 'Check it' : 'Show me how'}
      </button>
    ),
  };
}

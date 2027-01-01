import type { Deadline } from '../core/core';
import { capital } from '../find/find';
import type { Parts } from './StudyRoom';
import { count, due } from './study';
import type { Study } from './useStudy';

/** What has to be handed in, from the calendar of the university. */
export function deadlinesPage(study: Study): Parts {
  const { dates, wall, does, leftOut } = study;
  const open = dates.filter(({ done }) => !done);
  const finished = dates.filter(({ done }) => done);
  const coming = open.filter(({ over }) => !over);
  const isEmpty = dates.length === 0;
  const undo = leftOut !== null && (
    <p className="undo" role="status">
      It is not shown any more.
      <button type="button" className="link" onClick={() => void does.leaveOut(leftOut, false)}>
        Show it again
      </button>
    </p>
  );
  return {
    title: isEmpty
      ? 'No deadlines yet'
      : coming.length > 0
        ? `${count(coming.length, 'deadline')} to come`
        : 'Nothing to hand in',
    intro: isEmpty
      ? 'Bring the calendar file of your course page. Quintray shows what is due next.'
      : 'From your calendar files. Bring a newer one, and it is up to date.',
    body: (
      <>
        {isEmpty && (
          <div className="zone">
            <b>Drop a calendar here</b>a file that ends in .ics
          </div>
        )}
        {undo}
        <ul className="rows deadlines">
          {open.map((deadline) => (
            <DateRow key={deadline.id} {...{ deadline, wall, study }} />
          ))}
        </ul>
        {finished.length > 0 && (
          <details className="along">
            <summary>{finished.length} done</summary>
            <ul className="rows deadlines">
              {finished.map((deadline) => (
                <DateRow key={deadline.id} {...{ deadline, wall, study }} />
              ))}
            </ul>
          </details>
        )}
        <details className="along">
          <summary>Where to find a calendar file</summary>
          <p>
            Moodle: Calendar, then “Export calendar”. Canvas: Calendar, then “Calendar feed”, and
            save what opens. Google Calendar: Settings, then “Export”. It comes as a ZIP with the
            .ics file inside.
          </p>
        </details>
      </>
    ),
    action: (
      <button type="button" className="main" onClick={() => void does.chooseFiles()}>
        {isEmpty ? 'Choose a calendar file' : 'Bring a newer calendar'}
      </button>
    ),
  };
}

function DateRow({ deadline, wall, study }: { deadline: Deadline; wall: string; study: Study }) {
  const { id, title, note, place, subject, repeats, done, over } = deadline;
  const { finish, leaveOut } = study.does;
  const when = `${over && !done ? 'It was ' : ''}${due(deadline, wall)}`;
  return (
    <li className={over && !done ? 'over' : undefined}>
      <div>
        <b>{title}</b>
        <small className="when">{capital(when)}</small>
        {subject && <small>{subject}</small>}
      </div>
      <button
        type="button"
        className="link"
        aria-label={`${title} is ${done ? 'not done' : 'done'}`}
        onClick={() => void finish(id, !done)}
      >
        {done ? 'Not done' : 'Done'}
      </button>
      <details>
        <summary>More</summary>
        {place && <p>{place}</p>}
        {note && <p>{note}</p>}
        <button type="button" className="link more" onClick={() => void leaveOut(id, true)}>
          {repeats ? 'Do not show these any more' : 'Do not show this any more'}
        </button>
      </details>
    </li>
  );
}

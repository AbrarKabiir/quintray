import { useEffect, useId, useRef, useState } from 'react';
import type { Core, Named, Settings } from '../core/core';
import { today } from '../share/usePack';

type Assignment = Settings['assignment'];
interface Props {
  core: Core;
  assignment: Assignment;
  onAssignment: (assignment: Assignment) => void;
}

const FIRST = '{id}_{course}_{task}';
const PARTS = [
  ['id', 'Id'],
  ['course', 'Course'],
  ['task', 'Task'],
  ['name', 'Name'],
  ['date', 'Date'],
] as const;

/** The name that the university wants, with an example of it. */
export function NamePattern({ core, assignment, onAssignment }: Props) {
  const [pattern, setPattern] = useState(assignment.pattern);
  const [named, setNamed] = useState<Named | null>(null);
  const field = useRef<HTMLInputElement>(null);
  const newest = useRef(pattern);
  const id = useId();

  const example = (pattern: string) =>
    core.packName(pattern, {
      id: assignment.id.trim() || '2211043',
      course: assignment.course.trim() || 'CSE321',
      name: assignment.name.trim() || 'Your Name',
      task: 'Lab3',
      date: today(),
    });
  const first = useRef(example);
  useEffect(() => {
    void first.current(newest.current).then(setNamed);
  }, []);

  /** Counts as soon as it makes a name. */
  const write = async (pattern: string) => {
    newest.current = pattern;
    setPattern(pattern);
    const named = await example(pattern);
    if (newest.current !== pattern) return;
    setNamed(named);
    if (named.name) onAssignment({ ...assignment, pattern });
  };
  const put = (part: string) => {
    const { selectionStart, selectionEnd } = field.current ?? {};
    const start = selectionStart ?? pattern.length;
    const end = selectionEnd ?? start;
    void write(`${pattern.slice(0, start)}{${part}}${pattern.slice(end)}`);
    // Behind the new part, ready for "_" or "-".
    requestAnimationFrame(() => {
      const at = start + part.length + 2;
      field.current?.focus();
      field.current?.setSelectionRange(at, at);
    });
  };

  return (
    <fieldset className="pattern">
      <legend>How an assignment is named</legend>
      <input
        ref={field}
        type="text"
        className="field"
        autoComplete="off"
        spellCheck={false}
        maxLength={120}
        aria-label="Pattern of the name"
        aria-invalid={named?.name === null}
        aria-describedby={id}
        value={pattern}
        onChange={(event) => void write(event.target.value)}
      />
      <p id={id} className={named?.problem ? 'problem' : undefined} aria-live="polite">
        {named?.name ? `Looks like ${named.name}.zip` : named?.problem}
      </p>
      <div className="side-links">
        {PARTS.map(([part, name]) => (
          <button
            key={part}
            type="button"
            className="link"
            aria-label={`Put in ${part === 'id' ? 'your id' : part === 'name' ? 'your name' : `the ${part}`}`}
            onClick={() => put(part)}
          >
            {name}
          </button>
        ))}
      </div>
      {pattern !== FIRST && (
        <button type="button" className="link more" onClick={() => void write(FIRST)}>
          Back to the first pattern
        </button>
      )}
    </fieldset>
  );
}

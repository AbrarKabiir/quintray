import { useCallback, useRef, useState } from 'react';
import type { Checked, Core, Exercise, Topic } from '../core/core';

export const TOPICS: readonly [Topic, string][] = [
  ['numbers', 'Bases'],
  ['floats', 'Floats'],
  ['subnets', 'Subnets'],
  ['truth-tables', 'Logic'],
];

/** One question after the other. `onKept` hears when a wrong answer has become a card. */
export function usePractice(core: Core, onKept: () => void) {
  const [topic, setTopic] = useState<Topic>('numbers');
  const [exercise, setExercise] = useState<Exercise | null>(null);
  const [said, setSaid] = useState('');
  const [checked, setChecked] = useState<Checked | null>(null);
  const [score, setScore] = useState({ right: 0, all: 0 });
  const [problem, setProblem] = useState('');

  const isBusy = useRef(false);
  const alone = useCallback(async (work: () => Promise<void>) => {
    if (isBusy.current) return;
    isBusy.current = true;
    try {
      await work();
      setProblem('');
    } catch (error) {
      setProblem(String(error));
    }
    isBusy.current = false;
  }, []);

  const ask = useCallback(
    (topic: Topic) =>
      alone(async () => {
        const next = await core.makeExercise(topic);
        setTopic(topic);
        setExercise(next);
        setChecked(null);
        setSaid('');
      }),
    [alone, core],
  );
  const does = {
    choose: (topic: Topic) => void ask(topic),
    write: setSaid,
    next: () => void ask(topic),
    check: () => {
      if (!exercise || checked) return;
      void alone(async () => {
        const result = await core.checkExercise(exercise.topic, exercise.seed, said);
        setChecked(result);
        setScore(({ right, all }) => ({ right: right + (result.right ? 1 : 0), all: all + 1 }));
        if (!result.right) onKept();
      });
    },
  };
  return { topic, exercise, said, checked, score, problem, does };
}

import type { LearnState } from '../scene/learn';
import { dayName } from './study';
import type { Study } from './useStudy';

type Seen = Pick<Study, 'day' | 'page' | 'turned' | 'again'> & {
  practice: Pick<Study['practice'], 'exercise' | 'checked'>;
};
type Written = Pick<LearnState, 'question' | 'steps' | 'answer' | 'turned'>;

/** What the attic shows. The page beside it says the same, and more. */
export function boardOf({ day, page, turned, again, practice }: Seen): LearnState {
  const left = day?.open ?? 0;
  const done = day?.answered ?? 0;
  const card = again?.cards[again.at] ?? day?.asks?.card;
  if (page === 'practise' && practice.exercise) {
    const { exercise, checked } = practice;
    return {
      ...{ left, done, turned: false, question: exercise.question },
      steps: checked?.working ?? [],
      answer: checked?.answer ?? '',
    };
  }
  if (card) {
    const isTurned = again ? again.turned : turned !== null;
    return { left, done, ...written(card.words, isTurned) };
  }
  if (!day) return { left, done, ...plain('') };
  if (day.all === 0) return { left, done, ...plain('What do you want to remember?') };
  const next = day.next ? `\nBack ${dayName(day.next, day.today)}` : '';
  return { left, done, ...plain(`Done for today${next}`) };
}

const plain = (question: string): Written => ({ question, steps: [], answer: '', turned: false });

const written = (
  { front, back, working }: { front: string; back: string; working: string },
  turned: boolean,
): Written => ({
  question: front,
  steps: turned ? working.split('\n').filter((line) => line.trim()) : [],
  answer: turned ? back : '',
  turned,
});

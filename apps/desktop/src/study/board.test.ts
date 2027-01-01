import { describe, expect, it } from 'vitest';
import type { Card, StudyDay } from '../core/core';
import { boardOf } from './board';

const card = (front: string, back: string, working = ''): Card => ({
  ...{ id: 1, from: null },
  words: { front, back, working, tags: [], typed: null },
});
const day = (part: Partial<StudyDay> = {}): StudyDay => ({
  ...{ today: '2026-12-29', open: 3, new: 1, later: 0, answered: 2, all: 40, next: null },
  ...{ clockIsBehind: false, notice: null, aim: { known: 90, newADay: 20 } },
  asks: {
    card: card('−18 in 8 bits?', '11101110', 'flip\n\n+1'),
    isNew: false,
    days: [0, 1, 2, 4],
  },
  ...part,
});
const nothing = { exercise: null, checked: null };
const seen = { day: day(), page: 'today' as const, turned: null, again: null, practice: nothing };

describe('the blackboard', () => {
  it('has the question, and the way to the answer only after it is shown', () => {
    expect(boardOf(seen)).toEqual({
      ...{ question: '−18 in 8 bits?', steps: [], answer: '', left: 3, done: 2, turned: false },
    });
    const shown = boardOf({ ...seen, turned: { said: '', right: null } });
    expect(shown).toMatchObject({ steps: ['flip', '+1'], answer: '11101110', turned: true });
  });

  it('says when the day is done, and when the cards come back', () => {
    const over = day({ open: 0, asks: null, answered: 5, next: '2026-12-31' });
    expect(boardOf({ ...seen, day: over })).toMatchObject({
      ...{ question: 'Done for today\nBack on Thursday', answer: '', left: 0, done: 5 },
    });
    const none = day({ open: 0, asks: null, answered: 0, all: 0 });
    expect(boardOf({ ...seen, day: none }).question).toBe('What do you want to remember?');
    expect(boardOf({ ...seen, day: null }).question).toBe('');
  });

  it('follows the cards that are looked at once more', () => {
    const again = { cards: [card('a', 'b'), card('c', 'd')], at: 1, turned: true };
    expect(boardOf({ ...seen, again })).toMatchObject({ question: 'c', answer: 'd', turned: true });
  });

  it('does not say the answer of an exercise before it is checked', () => {
    const exercise = {
      ...{ topic: 'numbers' as const, seed: '1', question: '44 in binary?', form: '8 digits' },
    };
    const page = 'practise' as const;
    const asked = boardOf({ ...seen, page, practice: { exercise, checked: null } });
    expect(asked).toMatchObject({ question: '44 in binary?', answer: '', steps: [] });
    const checked = { right: false, answer: '00101100', working: ['32 + 8 + 4'], kept: true };
    expect(boardOf({ ...seen, page, practice: { exercise, checked } })).toMatchObject({
      ...{ answer: '00101100', steps: ['32 + 8 + 4'] },
    });
  });
});

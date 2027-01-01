import { expect, test } from 'vitest';
import type { FoundText } from '../core/core';
import { fromCalendar, fromCards, sentenceOf } from './bring';

test('a file with cards says what came of it', () => {
  const none = { added: 0, already: 0, notCards: 0, withMedia: 0 };
  expect(fromCards({ ...none, added: 1 })).toBe('1 card added.');
  expect(fromCards({ added: 120, already: 1, notCards: 2, withMedia: 1 })).toBe(
    '120 cards added, 1 was there already, 2 lines have no question or no answer, 1 card came without the picture or sound.',
  );
  expect(fromCards({ ...none, already: 5 })).toBe('No new cards, 5 were there already.');
});

test('a calendar says what came of it', () => {
  const none = { changed: 0, already: 0, cancelled: 0, over: 0, unclear: 0, unknownZone: 0 };
  expect(fromCalendar({ ...none, added: 4 })).toBe('4 deadlines added.');
  expect(fromCalendar({ ...none, added: 0, changed: 1, already: 3 })).toBe(
    'No new deadlines, 1 changed, 3 were there already.',
  );
  expect(fromCalendar({ ...none, added: 1, unknownZone: 1 })).toBe(
    '1 deadline added. Quintray does not know the time zone of 1, so check their time.',
  );
});

/** The word between the stars was found. */
function found(text: string): FoundText {
  const [before = '', word = '', after = ''] = text.split('*');
  const parts = [
    { text: before, marked: false },
    { text: word, marked: true },
    { text: after, marked: false },
  ].filter(({ text }) => text !== '');
  return {
    parts,
    first: word ? parts.findIndex(({ marked }) => marked) : null,
    startsLater: false,
    goesOn: false,
  };
}

test('a card from a page begins with the sentence that was found', () => {
  expect(sentenceOf(found('One. A *deadlock* needs four\nconditions. Two.'))).toBe(
    'A deadlock needs four conditions.',
  );
  // Full stops that end nothing.
  expect(sentenceOf(found('Split 192.168.10.0/24 into *subnets*. Now.'))).toBe(
    'Split 192.168.10.0/24 into subnets.',
  );
  // A heading ends with an empty line, and Bangla with a danda.
  expect(sentenceOf(found('Heading\n\n*Paging* is easy'))).toBe('Paging is easy');
  expect(sentenceOf(found('এটা এক। *ডেডলক* মানে অপেক্ষা। শেষ।'))).toBe('ডেডলক মানে অপেক্ষা।');
  expect(sentenceOf(found('*word*'))).toBe('word');
  expect(sentenceOf(found('no word was found here'))).toBe('no word was found here');
  expect(sentenceOf(found(`*a*${' b'.repeat(900)}`)).length).toBeLessThan(602);
});

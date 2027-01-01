import type { FoundText, NewCards, NewDates } from '../core/core';
import { count } from './study';

/** "2 cards added, 1 was there already." */
export function fromCards({ added, already, notCards, withMedia }: NewCards): string {
  const parts = [added > 0 ? `${count(added, 'card')} added` : 'No new cards'];
  if (already > 0) parts.push(`${count(already, 'was', 'were')} there already`);
  if (notCards > 0) {
    parts.push(`${count(notCards, 'line has', 'lines have')} no question or no answer`);
  }
  if (withMedia > 0) {
    parts.push(`${count(withMedia, 'card', 'cards')} came without the picture or sound`);
  }
  return `${parts.join(', ')}.`;
}

export function fromCalendar(news: NewDates): string {
  const parts = [news.added > 0 ? `${count(news.added, 'deadline')} added` : 'No new deadlines'];
  if (news.changed > 0) parts.push(`${news.changed} changed`);
  if (news.already > 0) parts.push(`${count(news.already, 'was', 'were')} there already`);
  if (news.cancelled > 0) parts.push(`${news.cancelled} cancelled`);
  if (news.over > 0) parts.push(`${count(news.over, 'is', 'are')} long over`);
  if (news.unclear > 0) parts.push(`${count(news.unclear, 'has', 'have')} no clear date`);
  const zone =
    news.unknownZone > 0
      ? ` Quintray does not know the time zone of ${news.unknownZone}, so check their time.`
      : '';
  return `${parts.join(', ')}.${zone}`;
}

/** Longer than this, a sentence is no answer any more. */
const LONGEST = 600;

/** The sentence around the first word that was found, as a first idea for a card. */
export function sentenceOf({ parts, first }: FoundText): string {
  const all = parts.map(({ text }) => text).join('');
  const before = parts.slice(0, first ?? 0).reduce((sum, { text }) => sum + text.length, 0);
  const word = first === null ? 0 : (parts[first]?.text.length ?? 0);
  // A full stop in "192.168" or "e.g." has no space and no capital letter behind it.
  const ends = [...all.matchAll(/[.!?।](?=\s+[\p{Lu}\p{Lo}\d]|\s*$)|\n\s*\n/gu)].map(
    ({ index, 0: mark }) => index + mark.length,
  );
  const from = ends.findLast((end) => end <= before) ?? 0;
  const to = ends.find((end) => end >= before + word) ?? all.length;
  const sentence = all.slice(from, to).replaceAll(/\s+/g, ' ').trim();
  return sentence.length > LONGEST ? `${sentence.slice(0, LONGEST).trimEnd()}…` : sentence;
}

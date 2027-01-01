import { describe, expect, test } from 'vitest';
import type { Deadline, StudyDay } from '../core/core';
import {
  clock,
  dayName,
  done,
  due,
  headline,
  howTyped,
  later,
  nextDeadline,
  story,
  todayLine,
  usual,
} from './study';

const day = (part: Partial<StudyDay> = {}): StudyDay => ({
  ...{ today: '2026-12-29', open: 3, new: 1, later: 0, answered: 0, all: 40, next: null },
  ...{ clockIsBehind: false, notice: null, asks: null, aim: { known: 90, newADay: 20 } },
  ...part,
});
const deadline = (part: Partial<Deadline> = {}): Deadline => ({
  ...{ id: 1, title: 'Networks lab 3', note: '', place: '', subject: 'CSE 321' },
  ...{ day: '2026-12-31', time: '23:59', repeats: false, done: false, over: false },
  ...part,
});

describe('the day', () => {
  test('counts what is left', () => {
    expect(headline(day())).toBe('3 cards left today');
    expect(headline(day({ open: 1 }))).toBe('1 card left today');
    expect(headline(day({ open: 1200 }))).toBe('1,200 cards left today');
    expect(headline(day({ open: 0 }))).toBe('Done for today');
    expect(headline(day({ open: 0, all: 0 }))).toBe('No cards yet');
  });

  test('says how many are new', () => {
    expect(story(day())).toBe('One of them is new.');
    expect(story(day({ new: 2 }))).toBe('2 of them are new.');
    expect(story(day({ new: 3 }))).toBe('All of them are new.');
    expect(story(day({ open: 1, new: 1 }))).toBe('It is a new one.');
    expect(story(day({ new: 0 }))).toBe('You have answered all of them before.');
    expect(story(day({ open: 1, new: 0 }))).toBe('You have answered it before.');
  });

  test('ends with the day when the next ones come', () => {
    const over = day({ open: 0, answered: 3, next: '2026-12-31' });
    expect(done(over)).toBe('3 cards answered. The next ones come back on Thursday.');
    expect(done(day({ open: 0, answered: 1 }))).toBe('1 card answered.');
    // Nothing was asked today at all.
    expect(done(day({ open: 0, next: '2026-12-30' }))).toBe('The next ones come back tomorrow.');
    expect(done(day({ open: 0 }))).toBe('');
    expect(done(day({ open: 0, later: 5, next: '2026-12-30' }))).toBe(
      'The next ones come back tomorrow. 5 new ones wait for another day.',
    );
  });
});

test('a day has a name when it is near', () => {
  const name = (iso: string) => dayName(iso, '2026-12-29');
  expect(name('2026-12-29')).toBe('today');
  expect(name('2026-12-28')).toBe('yesterday');
  expect(name('2026-12-30')).toBe('tomorrow');
  expect(name('2027-01-04')).toBe('on Monday');
  // A week later the same name would mean today.
  expect(name('2027-01-05')).toBe('on 5 January');
  expect(name('2027-12-29')).toBe('on 29 December 2027');
  expect(name('2026-12-20')).toBe('on 20 December');
});

test('buttons say when a card comes back', () => {
  expect([0, 1, 8, 29, 45, 54, 364, 800].map(later)).toEqual([
    'today',
    'tomorrow',
    '8 days',
    '29 days',
    '6 weeks',
    '8 weeks',
    '12 months',
    '2 years',
  ]);
});

test('the clock is the one of the preview', () => {
  expect(['23:59', '00:05', '12:00', '09:30'].map(clock)).toEqual([
    '11:59 pm',
    '12:05 am',
    '12 noon',
    '9:30 am',
  ]);
});

test('a typed answer decides which button Enter presses', () => {
  expect(usual(null)).toBe(3);
  expect(usual(true)).toBe(3);
  expect(usual(false)).toBe(1);
});

describe('a deadline', () => {
  test('says when it is due', () => {
    expect(due(deadline(), '2026-12-29')).toBe('on Thursday at 11:59 pm');
    expect(due(deadline({ time: null }), '2026-12-31')).toBe('today');
  });

  test('stands below the finished cards, the next open one', () => {
    const all = [deadline({ over: true }), deadline({ done: true }), deadline({ title: 'Exam' })];
    expect(nextDeadline(all, '2026-12-29')).toBe('Exam is due on Thursday at 11:59 pm.');
    expect(nextDeadline(all.slice(0, 2), '2026-12-29')).toBe('');
    // In half a year it is no news for this evening.
    expect(nextDeadline([deadline({ day: '2027-05-31' })], '2026-12-29')).toBe('');
  });

  test('stands in the greeting with the cards', () => {
    expect(todayLine(3, 1)).toBe('3 cards and 1 deadline today.');
    expect(todayLine(1, 0)).toBe('1 card today.');
    expect(todayLine(0, 2)).toBe('2 deadlines today.');
    expect(todayLine(0, 0)).toBe('');
  });
});

test('how an answer is compared follows from what it is', () => {
  expect(howTyped('443')).toBe('number');
  expect(howTyped('-18.5')).toBe('number');
  expect(howTyped('00101100')).toBe('digits');
  expect(howTyped('0')).toBe('number');
  expect(howTyped('0.15625')).toBe('number');
  expect(howTyped('192.168.10.64/26')).toBe('text');
  expect(howTyped('mutual exclusion')).toBe('text');
});

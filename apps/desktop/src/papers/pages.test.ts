import { describe, expect, it } from 'vitest';
import {
  allPages,
  areOut,
  between,
  bring,
  isChanged,
  kept,
  leaveOut,
  names,
  type Place,
  placeName,
  shift,
  turn,
} from './pages';

const six = allPages(6);
const order = (places: readonly Place[]) => places.map(({ page }) => page + 1).join('');
/** Pages by the number that a person sees. */
const pages = (...numbers: number[]) => new Set(numbers.map((number) => number - 1));

describe('moving pages', () => {
  it('goes one place on, and the others make room', () => {
    expect(order(shift(six, pages(3), -1))).toBe('132456');
    expect(order(shift(six, pages(3), 1))).toBe('124356');
    expect(order(shift(six, pages(2, 3), 1))).toBe('142356');
    expect(order(shift(six, pages(2, 5), -1))).toBe('213546');
  });

  it('stops at the ends without mixing the chosen ones up', () => {
    expect(order(shift(six, pages(1, 2), -1))).toBe('123456');
    expect(order(shift(six, pages(1, 3), -1))).toBe('132456');
    expect(order(shift(six, pages(5, 6), 1))).toBe('123456');
    expect(isChanged(shift(six, pages(1), -1))).toBe(false);
  });

  it('puts what was pulled between two others', () => {
    expect(order(bring(six, pages(5), 1))).toBe('152346');
    expect(order(bring(six, pages(1), 6))).toBe('234561');
    // Chosen pages from different places come together, in their order.
    expect(order(bring(six, pages(6, 2), 3))).toBe('132645');
    // Dropped on its own place, nothing changes.
    expect(order(bring(six, pages(3), 2))).toBe('123456');
    expect(order(bring(six, pages(3), 3))).toBe('123456');
  });
});

describe('turning and leaving out', () => {
  it('turns by a quarter, and four of them are none', () => {
    let places = turn(six, pages(2));
    expect(places[1]?.turn).toBe(90);
    for (let i = 0; i < 3; i++) places = turn(places, pages(2));
    expect(isChanged(places)).toBe(false);
  });

  it('leaves out, and puts back only when all are out', () => {
    const one = leaveOut(six, pages(2));
    expect(order(kept(one))).toBe('13456');
    expect(areOut(one, pages(2))).toBe(true);
    expect(areOut(one, pages(2, 3))).toBe(false);
    const two = leaveOut(one, pages(2, 3));
    expect(order(kept(two))).toBe('1456');
    expect(isChanged(leaveOut(two, pages(2, 3)))).toBe(false);
    expect(areOut(six, new Set())).toBe(false);
  });
});

describe('choosing', () => {
  it('takes everything between two pages, as they lie now', () => {
    const moved = bring(six, pages(6), 0);
    expect(between(moved, 5, 1)).toEqual(pages(6, 1, 2));
    expect(between(moved, 1, 5)).toEqual(pages(6, 1, 2));
    expect(between(six, 2, 2)).toEqual(pages(3));
  });
});

describe('what is said about pages', () => {
  it('names them by the number in the old PDF', () => {
    expect(names(pages(3))).toBe('Page 3');
    expect(names(pages(5, 3))).toBe('Pages 3 and 5');
    expect(names(pages(1, 2, 3, 4))).toBe('4 pages');
  });

  it('says where a page is now and what happens to it', () => {
    const [first] = six as [Place];
    expect(placeName(first, 0)).toBe('Page 1');
    expect(placeName(first, 4)).toBe('Page 1, now number 5');
    expect(placeName({ ...first, turn: 270 }, 0)).toBe('Page 1, turned to the left');
    expect(placeName({ ...first, turn: 90, out: true }, 0)).toBe(
      'Page 1, turned to the right, left out',
    );
  });
});

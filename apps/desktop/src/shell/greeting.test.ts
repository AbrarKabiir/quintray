import { expect, test } from 'vitest';
import { greeting } from './greeting';

test('the greeting fits the hour', () => {
  const at = (hour: number) => greeting(new Date(2026, 0, 5, hour));
  expect(at(3)).toBe('Still up?');
  expect(at(5)).toBe('Good morning');
  expect(at(12)).toBe('Good afternoon');
  expect(at(17)).toBe('Good evening');
  expect(at(23)).toBe('Good evening');
});

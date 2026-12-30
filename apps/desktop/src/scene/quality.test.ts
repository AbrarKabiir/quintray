import { describe, expect, it } from 'vitest';
import { FrameWatch, onLargeScreen, SHARPEST, startingSharpness, stepDown } from './quality';

const run = (watch: FrameWatch, frames: number, fps: number) => {
  let steps = 0;
  for (let i = 0; i < frames; i++) if (watch.add(1 / fps)) steps++;
  return steps;
};

describe('sharpness follows speed', () => {
  it('starts at the screen or 1.5, whichever is lower', () => {
    expect(startingSharpness(1)).toBe(1);
    expect(startingSharpness(1.25)).toBe(1.25);
    expect(startingSharpness(3)).toBe(SHARPEST);
  });

  it('drops one step at a time and stops at 0.75', () => {
    expect(stepDown(1.5)).toBe(1.25);
    expect(stepDown(1)).toBe(0.75);
    expect(stepDown(0.75)).toBe(0.75);
  });

  it('is a fifth lower on a large screen, but never below 0.75', () => {
    expect(onLargeScreen(1)).toBeCloseTo(0.8);
    expect(onLargeScreen(1.5)).toBeCloseTo(1.2);
    expect(onLargeScreen(0.75)).toBe(0.75);
  });

  it('leaves a smooth house alone', () => {
    expect(run(new FrameWatch(), 600, 60)).toBe(0);
    expect(run(new FrameWatch(), 600, 45)).toBe(0);
  });

  it('drops when the house stays below 40 frames a second', () => {
    expect(run(new FrameWatch(), 120, 30)).toBeGreaterThan(0);
  });

  it('forgives a slow start, while the page is still loading', () => {
    const watch = new FrameWatch();
    expect(run(watch, 40, 20)).toBe(0);
    expect(run(watch, 600, 60)).toBe(0);
  });

  it('forgives one slow moment, such as the first frame', () => {
    const watch = new FrameWatch();
    expect(watch.add(0.6)).toBe(false);
    expect(run(watch, 60, 60)).toBe(0);
  });

  it('does not count the pause between two movements as a slow frame', () => {
    const watch = new FrameWatch();
    let steps = 0;
    for (let i = 0; i < 20; i++) {
      watch.pause();
      steps += watch.add(3) ? 1 : 0;
      steps += run(watch, 8, 60);
    }
    expect(steps).toBe(0);
  });
});

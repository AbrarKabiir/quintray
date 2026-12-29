import { describe, expect, it } from 'vitest';
import { houseSprings } from './motion';
import { Springs } from './springs';

const FRAME = 1 / 60;
const LONGEST = 6; // seconds. Longer than this and the house would still be drawing at rest.

function secondsToRest(springs: Springs): number {
  let time = 0;
  while (springs.step(FRAME)) {
    time += FRAME;
    if (time > 60) return Number.POSITIVE_INFINITY;
  }
  return time;
}

describe('springs', () => {
  it('ends exactly on its target', () => {
    const springs = new Springs();
    const door = springs.add(0);
    door.target = 1;
    secondsToRest(springs);
    expect(door.x).toBe(1);
    expect(door.v).toBe(0);
  });

  it('survives a long pause without flying away', () => {
    const springs = new Springs();
    const door = springs.add(0, 90, 12);
    door.target = 1;
    springs.step(30);
    expect(Math.abs(door.x)).toBeLessThan(2);
    expect(secondsToRest(springs)).toBeLessThan(LONGEST);
  });

  it('jumps to the target when motion is not wanted', () => {
    const springs = new Springs();
    const door = springs.add(0);
    door.target = 1;
    door.v = 5;
    springs.jump();
    expect(door.x).toBe(1);
    expect(springs.step(FRAME)).toBe(false);
  });
});

describe('the house', () => {
  it('has only springs that come to rest', () => {
    const house = houseSprings();
    for (const [name, spring] of house.named()) {
      spring.target += 1;
      spring.v = 5;
      expect(secondsToRest(house.springs), name).toBeLessThan(LONGEST);
    }
  });

  // Each frame takes time away from the encoder, which shares the chip and the memory.
  it('has a file in the machine and rests again within 1.8 seconds', () => {
    const house = houseSprings();
    const card = house.cards[0];
    if (!card) throw new Error('the belt has no space');
    Object.assign(card.x, { x: -0.4, target: 0 });
    Object.assign(card.z, { x: 0.35, target: 0.1 });
    house.turn.target += Math.PI * 2;
    house.rooms.convert.glow.v = 4;
    house.squash.v = 1.4;
    expect(secondsToRest(house.springs)).toBeLessThan(1.8);
  });

  it('comes to rest when everything is pushed at once', () => {
    const house = houseSprings();
    for (const [, spring] of house.named()) {
      spring.target += 1;
      spring.v = 5;
    }
    expect(secondsToRest(house.springs)).toBeLessThan(LONGEST);
  });
});

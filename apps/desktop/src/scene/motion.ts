import { DESK_SPACES } from './desk';
import { BOOKS } from './hunt';
import { SLABS } from './learn';
import { BELT_SPACES } from './parts';
import { TOOLS, type Tool } from './seasons';
import { type Spring, Springs } from './springs';

/** Everything that can move in the house, and nothing else. The numbers come from the preview. */

export interface RoomSprings {
  /** 0 in the house, 1 slid out like a tray. */
  out: Spring;
  /** 1 while the pointer is over it. */
  hover: Spring;
  /** How bright its lamp is. */
  glow: Spring;
}

export interface CardSprings {
  x: Spring;
  z: Spring;
  /** 0 when the space on the belt is empty. */
  size: Spring;
}

/** A sheet on the desk of the office. */
export interface PaperSprings {
  x: Spring;
  y: Spring;
  z: Spring;
  turn: Spring;
  lean: Spring;
  /** 0 when its space is empty. */
  size: Spring;
}

/** A card on the desk of the attic. */
export interface SlabSprings {
  x: Spring;
  y: Spring;
  z: Spring;
  turn: Spring;
  /** 0 stands in the hand, 1 lies on the pile. */
  flat: Spring;
  /** 1 when its answer is up. */
  over: Spring;
  size: Spring;
}

export interface HouseSprings {
  springs: Springs;
  rooms: Record<Tool, RoomSprings>;
  cards: CardSprings[];
  papers: PaperSprings[];
  /** 1 while a clip holds the papers. */
  clip: Spring;
  /** How far the scanner is open, in radians. */
  lid: Spring;
  /** The light of the scanner, from one side to the other. */
  beam: Spring;
  /** The side of the parcel on the scale. */
  parcel: Spring;
  /** From the left end of the dial to the right one. */
  needle: Spring;
  /** 1 once the tick is on the parcel and the paper plane is in the air. */
  sent: Spring;
  /** Where the magnifying glass is over the open book, in shares of it. */
  lensX: Spring;
  lensY: Spring;
  /** 1 while a book that was found is out of the shelf. */
  books: Spring[];
  /** The cards of today. */
  slabs: SlabSprings[];
  /** The cap flies when the last one is answered, and falls back on its books. */
  toss: Spring;
  /** The gears and the arrows on the machine. */
  turn: Spring;
  /** The angle of the whole house. */
  angle: Spring;
  /** Where the pointer is, from -1 to 1. The house leans towards it a little. */
  pointerX: Spring;
  pointerY: Spring;
  /** The house gives way a little when something lands in it. */
  squash: Spring;
  hop: Spring;
  /** The camera comes in once at the start. */
  arrive: Spring;
  /** 0 is the last light, 1 is the new one. */
  light: Spring;
  /** 0 is winter, 1 is summer. */
  season: Spring;
  named(): Generator<[string, Spring]>;
}

export const LAMP_RESTING = 0.42;
/** The lid of the scanner is a little open, and wide open for a scan. */
export const LID_AJAR = 0.42;
export const LID_WIDE = 1.42;

/** A third of a pixel at the edge of the largest gear. */
const UNSEEN_TURN = 0.015;
/** Less than one of the 255 steps of a colour. */
const UNSEEN_LIGHT = 0.003;

export function houseSprings(): HouseSprings {
  const springs = new Springs();
  const room = (): RoomSprings => ({
    out: springs.add(0, 26, 9),
    hover: springs.add(0, 70, 14),
    glow: springs.add(LAMP_RESTING, 18, 7, UNSEEN_LIGHT),
  });
  const house = {
    springs,
    rooms: {
      convert: room(),
      documents: room(),
      share: room(),
      find: room(),
      study: room(),
    },
    cards: Array.from({ length: BELT_SPACES }, () => ({
      x: springs.add(-1.1, 24, 8.6),
      z: springs.add(0.35, 24, 8.6),
      size: springs.add(0, 30, 9),
    })),
    papers: Array.from({ length: DESK_SPACES }, () => ({
      x: springs.add(0, 24, 8.6),
      y: springs.add(0, 34, 10),
      z: springs.add(0, 24, 8.6),
      turn: springs.add(0, 24, 8.6),
      lean: springs.add(0, 24, 8.6),
      size: springs.add(0, 34, 10),
    })),
    clip: springs.add(0, 40, 10),
    lid: springs.add(LID_AJAR, 30, 9),
    beam: springs.add(0, 7, 5.2),
    parcel: springs.add(0.38, 60, 11),
    needle: springs.add(0, 40, 9),
    sent: springs.add(0, 9, 4.4),
    lensX: springs.add(0.5, 26, 8),
    lensY: springs.add(0.5, 26, 8),
    books: Array.from({ length: BOOKS }, () => springs.add(0, 30, 8)),
    slabs: Array.from({ length: SLABS }, () => ({
      x: springs.add(0, 30, 9),
      y: springs.add(0, 30, 9),
      z: springs.add(0, 30, 9),
      turn: springs.add(0, 30, 9),
      flat: springs.add(0, 30, 9),
      over: springs.add(0, 40, 10),
      size: springs.add(0, 34, 10),
    })),
    toss: springs.add(0, 26, 5),
    turn: springs.add(0, 16, 7, UNSEEN_TURN),
    angle: springs.add(0.3, 20, 8.5),
    pointerX: springs.add(0, 22, 9),
    pointerY: springs.add(0, 22, 9),
    squash: springs.add(0, 90, 12),
    hop: springs.add(0, 60, 10),
    arrive: springs.add(1, 3.2, 3.4),
    light: springs.add(1, 9, 6),
    season: springs.add(0, 7, 5.6),
  };
  return {
    ...house,
    *named() {
      for (const tool of TOOLS) {
        for (const [name, spring] of Object.entries(house.rooms[tool])) {
          yield [`${tool} ${name}`, spring];
        }
      }
      for (const [i, card] of house.cards.entries()) {
        for (const [name, spring] of Object.entries(card)) yield [`card ${i} ${name}`, spring];
      }
      for (const [i, paper] of house.papers.entries()) {
        for (const [name, spring] of Object.entries(paper)) yield [`paper ${i} ${name}`, spring];
      }
      for (const [i, slab] of house.slabs.entries()) {
        for (const [name, spring] of Object.entries(slab)) yield [`slab ${i} ${name}`, spring];
      }
      const { clip, lid, beam, toss, turn, angle, pointerX, pointerY } = house;
      for (const [i, book] of house.books.entries()) yield [`book ${i}`, book];
      const { parcel, needle, sent, lensX, lensY } = house;
      const { squash, hop, arrive, light, season } = house;
      yield* Object.entries({
        clip,
        lid,
        beam,
        parcel,
        needle,
        sent,
        lensX,
        lensY,
        toss,
        turn,
        angle,
        pointerX,
        pointerY,
        squash,
        hop,
        arrive,
        light,
        season,
      });
    },
  };
}

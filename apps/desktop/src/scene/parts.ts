import { type BufferGeometry, CircleGeometry, PlaneGeometry } from 'three';
import { DESK_SPACES } from './desk';
import { BOOKS } from './hunt';
import { Kit, type Triple } from './kit';
import { SLABS } from './learn';
import { ground, summer, winter } from './outside';
import { CARD, card, convertRoom, GEARS, gear } from './rooms/convert';
import { clip, deskSheet, deskSheetFace, documentsRoom, lid, light } from './rooms/documents';
import { findRoom, lens, lensGlass, openPage, shelfBook } from './rooms/find';
import { hand, parcel, plane, dialFace as scaleFace, shareRoom, tick } from './rooms/share';
import { blackboardFace, flashCard, graduationCap, studyRoom } from './rooms/study';
import type { Tool } from './seasons';
import { shell } from './shell';

/** How many files the belt can hold: three waiting, one in the machine and three finished. */
export const BELT_SPACES = 7;

export const ROOM_SHAPES: Record<Tool, () => BufferGeometry> = {
  convert: convertRoom,
  documents: documentsRoom,
  share: shareRoom,
  find: findRoom,
  study: studyRoom,
};

/** The glowing face of the machine, with two arrows drawn on it. */
export const DIAL: { radius: number; at: Triple } = { radius: 0.158, at: [0, 0.69, 0.352] };

export const cardFace = () => new PlaneGeometry(CARD.width - 0.03, CARD.height - 0.03);
export const dialFace = () => new CircleGeometry(DIAL.radius, 40);

export interface Part {
  name: string;
  shape: BufferGeometry;
  castsShadow: boolean;
  /** How many of them can be on screen at once. Each one is a draw call. */
  copies: number;
}

/** Everything the house can draw at the same moment. The tests hold this against the budget. */
export function partsOfTheHouse(): Part[] {
  const part = (name: string, shape: BufferGeometry, castsShadow = true, copies = 1): Part => ({
    name,
    shape,
    castsShadow,
    copies,
  });
  const plain = (shape: BufferGeometry) => new Kit(1).add(shape, '#ffffff').build();
  return [
    part('ground', plain(ground()), false),
    part('shell', shell()),
    part('winter', winter()),
    part('summer', summer()),
    ...Object.entries(ROOM_SHAPES).map(([tool, build]) => part(`${tool} room`, build())),
    ...GEARS.map((g) => part(`gear with ${g.teeth} teeth`, gear(g))),
    part('dial', plain(dialFace()), false),
    part('card', card(), true, BELT_SPACES),
    part('card face', plain(cardFace()), false, BELT_SPACES),
    part('sheet', deskSheet(), true, DESK_SPACES),
    part('sheet face', plain(deskSheetFace()), false, DESK_SPACES),
    part('clip', clip()),
    part('lid', lid()),
    part('light of the scanner', plain(light()), false),
    part('parcel', parcel()),
    part('tick', plain(tick()), false),
    part('dial of the scale', plain(scaleFace()), false),
    part('needle', hand(), false),
    part('paper plane', plane()),
    part('open page', plain(openPage()), false),
    part('magnifying glass', lens()),
    part('what the glass shows', plain(lensGlass()), false),
    part('found book', shelfBook(0), true, BOOKS),
    part('blackboard', plain(blackboardFace()), false),
    part('flash card', plain(flashCard(0)), true, SLABS),
    part('cap', graduationCap()),
  ];
}

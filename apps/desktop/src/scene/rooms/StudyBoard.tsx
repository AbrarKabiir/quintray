import { useEffect, useLayoutEffect, useMemo, useRef } from 'react';
import type { Mesh } from 'three';
import { boardPicture, flashPicture } from '../faces';
import { isLastOne, type LearnState, SLABS, slabs } from '../learn';
import type { HouseSprings } from '../motion';
import { facePaint, type Paint } from '../paint';
import { BOARD_AT, blackboardFace, CAP_AT, flashCard, graduationCap } from './study';

/** What the house asks of its attic. */
export interface Attic {
  /** Puts everything where its spring is. The house calls it once for each frame. */
  move: (brightness: number) => void;
  /** What can be seen there, for the tests. */
  seen: () => {
    board: string;
    answer: string;
    hand: number;
    pile: number;
    turned: boolean;
    /** How often the cap was thrown. */
    flights: number;
  };
}

export const NO_ATTIC: Attic = {
  move: () => {},
  seen: () => ({ board: '', answer: '', hand: 0, pile: 0, turned: false, flights: 0 }),
};

interface Props {
  learn: LearnState;
  springs: HouseSprings;
  paint: Paint;
  hold: { current: Attic };
  /** Asks for a frame. */
  draw: () => void;
}

/** Thrown up, it comes down again by itself. */
const THROW = 5;

/** What can move in the attic: the chalk on the board, the cards of today, and the cap once a day. */
export function StudyBoard({ learn, springs: s, paint, hold, draw }: Props) {
  const cap = useRef<Mesh>(null);
  const cards = useRef<(Mesh | null)[]>([]);
  const shapes = useMemo(() => ({ board: blackboardFace(), cap: graduationCap() }), []);
  const slabShapes = useMemo(() => Array.from({ length: SLABS }, (_, i) => flashCard(i)), []);
  const faces = useMemo(() => {
    const board = boardPicture();
    const flash = flashPicture();
    return { board, flash, chalk: facePaint(board.texture), card: facePaint(flash.texture) };
  }, []);
  const before = useRef<LearnState | null>(null);
  const numbers = useRef<number[]>([]);
  const flights = useRef(0);

  useEffect(() => {
    for (const [i, at] of slabs(learn).entries()) {
      const slab = s.slabs[i];
      if (!slab) continue;
      const isOnTop = at.number === learn.done;
      slab.x.target = at.x;
      slab.y.target = at.y;
      slab.z.target = at.z;
      slab.turn.target = at.turn;
      slab.flat.target = at.flat;
      slab.size.target = at.size;
      // It lies on the pile as it was turned: with the answer up.
      slab.over.target = at.flat === 1 || (isOnTop && learn.turned) ? 1 : 0;
      // A slab that has become another card starts where that card belongs, and grows there.
      const isAnother = numbers.current[i] !== at.number;
      if (isAnother) {
        for (const spring of [slab.x, slab.y, slab.z, slab.turn, slab.flat, slab.over]) {
          spring.x = spring.target;
          spring.v = 0;
        }
        slab.size.x = before.current ? 0 : at.size;
      }
      numbers.current[i] = at.number;
    }
    if (before.current && isLastOne(before.current, learn)) {
      s.toss.v = THROW;
      flights.current += 1;
    }
    before.current = learn;
    faces.board.show(learn);
    draw();
  }, [learn, s, faces, draw]);

  useLayoutEffect(() => {
    const move = (brightness: number) => {
      for (const [i, { x, y, z, turn, flat, over, size }] of s.slabs.entries()) {
        const card = cards.current[i];
        if (!card) continue;
        card.visible = size.x > 0.02;
        card.scale.setScalar(Math.max(0.001, size.x));
        card.position.set(x.x, y.x, z.x);
        card.rotation.set(-0.1 - flat.x * 1.3, over.x * Math.PI, turn.x);
      }
      const [x, y, z] = CAP_AT;
      cap.current?.position.set(x, y + Math.abs(s.toss.x) * 0.5, z);
      cap.current?.rotation.set(0, s.toss.x * 3, s.toss.x * 1.4);
      faces.chalk.emissiveIntensity = 0.12 + 0.42 * brightness;
      faces.card.emissiveIntensity = 0.12 + 0.42 * brightness;
    };
    const seen = () => {
      const there = s.slabs.filter(({ size }) => size.x > 0.5);
      return {
        board: before.current?.question ?? '',
        answer: before.current?.answer ?? '',
        hand: there.filter(({ flat }) => flat.x < 0.5).length,
        pile: there.filter(({ flat }) => flat.x > 0.5).length,
        turned: there.some(({ flat, over }) => flat.x < 0.5 && over.x > 0.5),
        flights: flights.current,
      };
    };
    hold.current = { move, seen };
    return () => {
      hold.current = NO_ATTIC;
    };
  }, [s, faces, hold]);

  // The canvas throws everything away by itself when the house goes. These were made here.
  useEffect(
    () => () => {
      for (const shape of [...Object.values(shapes), ...slabShapes]) shape.dispose();
      faces.chalk.dispose();
      faces.card.dispose();
      faces.board.dispose();
      faces.flash.dispose();
    },
    [shapes, slabShapes, faces],
  );

  return (
    <>
      <mesh geometry={shapes.board} material={faces.chalk} position={BOARD_AT} />
      <mesh ref={cap} geometry={shapes.cap} material={paint} position={CAP_AT} castShadow />
      {slabShapes.map((shape, i) => (
        <mesh
          // biome-ignore lint/suspicious/noArrayIndexKey: a slab is its number
          key={i}
          ref={(mesh) => {
            cards.current[i] = mesh;
          }}
          geometry={shape}
          material={faces.card}
          castShadow
          receiveShadow
        />
      ))}
    </>
  );
}

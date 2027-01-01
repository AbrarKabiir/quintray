import { useEffect, useLayoutEffect, useMemo, useRef } from 'react';
import type { Group, Mesh } from 'three';
import { bookPicture } from '../faces';
import { type HuntState, hunt } from '../hunt';
import { BACK } from '../measures';
import type { HouseSprings } from '../motion';
import { facePaint, type Paint } from '../paint';
import { BOOK_AT, BOOK_TILT, lens, lensGlass, openPage, SHELF_SPACES, shelfBook } from './find';

/** What the house asks of its library. */
export interface Library {
  /** Puts everything where its spring is. The house calls it once for each frame. */
  move: (brightness: number) => void;
  /** What can be seen there, for the tests. */
  seen: () => { word: string; lens: [number, number]; books: number };
}

export const NO_LIBRARY: Library = {
  move: () => {},
  seen: () => ({ word: '', lens: [0.5, 0.5], books: 0 }),
};

interface Props {
  search: HuntState;
  springs: HouseSprings;
  paint: Paint;
  hold: { current: Library };
  /** Asks for a frame. */
  draw: () => void;
}

/** What can move in the library: the glass over the open book, and three books in the shelves. */
export function FindBook({ search, springs: s, paint, hold, draw }: Props) {
  const glass = useRef<Group>(null);
  const books = useRef<(Mesh | null)[]>([]);
  const shapes = useMemo(() => ({ page: openPage(), lens: lens(), glass: lensGlass() }), []);
  const spines = useMemo(() => SHELF_SPACES.map((_, i) => shelfBook(i)), []);
  const faces = useMemo(() => {
    const book = bookPicture();
    return { book, page: facePaint(book.texture), big: facePaint(book.big) };
  }, []);
  const word = useRef('');
  const isFirst = useRef(true);

  useEffect(() => {
    const now = hunt(search);
    s.lensX.target = now.at[0];
    s.lensY.target = now.at[1];
    for (const [i, book] of s.books.entries()) book.target = i < now.books ? 1 : 0;
    if (isFirst.current) {
      for (const spring of [s.lensX, s.lensY, ...s.books]) spring.x = spring.target;
    }
    isFirst.current = false;
    word.current = now.word;
    faces.book.show(now.word, now.at);
    draw();
  }, [search, s, faces, draw]);

  useLayoutEffect(() => {
    const move = (brightness: number) => {
      const [x, y] = [s.lensX.x, s.lensY.x];
      glass.current?.position.set((x - 0.5) * 0.8, (y - 0.5) * 0.5, 0.17);
      faces.book.look(x, y);
      for (const [i, spring] of s.books.entries()) {
        const book = books.current[i];
        const at = SHELF_SPACES[i];
        if (!book || !at) continue;
        book.visible = spring.x > 0.02;
        book.position.set(at[0], at[1], BACK + 0.14 + spring.x * 0.16);
        book.rotation.x = spring.x * 0.12;
      }
      const light = 0.12 + 0.42 * brightness;
      faces.page.emissiveIntensity = light;
      faces.big.emissiveIntensity = light;
    };
    const seen = () => ({
      word: word.current,
      lens: [s.lensX.x, s.lensY.x] as [number, number],
      books: s.books.filter(({ x }) => x > 0.5).length,
    });
    hold.current = { move, seen };
    return () => {
      hold.current = NO_LIBRARY;
    };
  }, [s, faces, hold]);

  // The canvas throws everything away by itself when the house goes. These were made here.
  useEffect(
    () => () => {
      for (const shape of [...Object.values(shapes), ...spines]) shape.dispose();
      faces.page.dispose();
      faces.big.dispose();
      faces.book.dispose();
    },
    [shapes, spines, faces],
  );

  return (
    <>
      <group position={BOOK_AT} rotation={[BOOK_TILT, 0, 0]}>
        <mesh geometry={shapes.page} material={faces.page} receiveShadow />
        <group ref={glass} rotation={[0.1, 0.08, 0]}>
          <mesh geometry={shapes.lens} material={paint} castShadow />
          <mesh geometry={shapes.glass} material={faces.big} position={[0, 0, 0.004]} />
        </group>
      </group>
      {spines.map((spine, i) => (
        <mesh
          // biome-ignore lint/suspicious/noArrayIndexKey: a space in the shelf is its number
          key={i}
          ref={(mesh) => {
            books.current[i] = mesh;
          }}
          geometry={spine}
          material={paint}
          castShadow
        />
      ))}
    </>
  );
}

import { useEffect, useLayoutEffect, useMemo, useRef } from 'react';
import { type Group, type Mesh, MeshBasicMaterial } from 'three';
import { DESK_SPACES, type DeskState, type PlacedPaper, placeOnDesk } from '../desk';
import { sheetPicture } from '../faces';
import { type HouseSprings, LID_AJAR, LID_WIDE } from '../motion';
import { facePaint, type Paint } from '../paint';
import { clip, deskSheet, deskSheetFace, HINGE, lid, light } from './documents';

/** What the house asks of its desk. */
export interface Desk {
  /** Puts everything where its spring is. The house calls it once for each frame. */
  move: (brightness: number) => void;
  /** What can be seen there, for the tests. */
  seen: () => { papers: string[]; bound: boolean; open: boolean };
}

export const NO_DESK: Desk = {
  move: () => {},
  seen: () => ({ papers: [], bound: false, open: false }),
};

interface Props {
  desk: DeskState;
  springs: HouseSprings;
  paint: Paint;
  hold: { current: Desk };
  /** Asks for a frame. */
  draw: () => void;
}

/** What can move in the office: the sheets, the clip and the scanner. */
export function OfficeDesk({ desk, springs: s, paint, hold, draw }: Props) {
  const sheets = useRef<(Group | null)[]>([]);
  const holder = useRef<Mesh>(null);
  const cover = useRef<Mesh>(null);
  const beam = useRef<Mesh>(null);
  const shapes = useMemo(
    () => ({ sheet: deskSheet(), face: deskSheetFace(), clip: clip(), lid: lid(), light: light() }),
    [],
  );
  const faces = useMemo(
    () =>
      Array.from({ length: DESK_SPACES }, () => {
        const picture = sheetPicture();
        return { picture, paint: facePaint(picture.texture) };
      }),
    [],
  );
  const bright = useMemo(() => new MeshBasicMaterial({ color: '#e8ffff' }), []);
  /** Which paper stands on which space. */
  const spaces = useRef<(PlacedPaper | null)[]>(new Array(DESK_SPACES).fill(null));
  const before = useRef<DeskState | null>(null);
  /** The papers in the order of the person, for the tests. */
  const order = useRef<string[]>([]);

  useEffect(() => {
    const placed = placeOnDesk(desk);
    const all = spaces.current;
    order.current = placed.map(({ id }) => id);
    for (const [i, there] of all.entries()) {
      if (!there || placed.some(({ id }) => id === there.id)) continue;
      all[i] = null;
      const spring = s.papers[i];
      if (spring) spring.size.target = 0;
    }
    for (const paper of placed) {
      let i = all.findIndex((there) => there?.id === paper.id);
      const isNew = i < 0;
      if (isNew) i = freeSpace(all, s);
      const [spring, face] = [s.papers[i], faces[i]];
      if (!spring || !face) continue;
      all[i] = paper;
      const [x, y, z] = paper.at;
      const to = { x, y, z, turn: paper.turn, lean: paper.lean, size: 1 };
      for (const [name, target] of Object.entries(to)) {
        const one = spring[name as keyof typeof to];
        one.target = target;
        // The first ones are simply there. Later ones come down from above.
        if (isNew) one.x = !before.current ? target : name === 'size' ? 0 : target;
      }
      if (isNew && before.current) spring.y.x = y + 0.3;
      face.picture.show(paper.label, paper.name);
    }
    s.clip.target = desk.bound ? 1 : 0;
    s.lid.target = desk.scans ? LID_WIDE : LID_AJAR;
    const was = before.current;
    if (was) {
      if (desk.scans && !was.scans) {
        // The light passes under the lid once.
        s.beam.x = 0;
        s.beam.target = 1;
      }
      if (desk.bound && !was.bound) s.hop.v = 0.4;
      else if (desk.made.length > was.made.length) s.squash.v = 1.6;
      else s.rooms.documents.glow.v = 3;
    }
    before.current = desk;
    draw();
  }, [desk, s, faces, draw]);

  useLayoutEffect(() => {
    const move = (brightness: number) => {
      for (const [i, spring] of s.papers.entries()) {
        const group = sheets.current[i];
        const face = faces[i];
        if (!group || !face) continue;
        const { x, y, z, turn, lean, size } = spring;
        group.visible = size.x > 0.01;
        group.scale.setScalar(Math.max(0.001, size.x));
        group.position.set(x.x, y.x, z.x);
        group.rotation.set(-0.08, turn.x, lean.x);
        face.paint.emissiveIntensity = 0.12 + 0.42 * brightness;
      }
      if (holder.current) {
        holder.current.visible = s.clip.x > 0.01;
        holder.current.scale.setScalar(Math.max(0.001, s.clip.x));
      }
      if (cover.current) cover.current.rotation.x = -s.lid.x;
      if (beam.current) {
        beam.current.visible = s.beam.x > 0.02 && s.beam.x < 0.98;
        beam.current.position.x = HINGE[0] - 0.19 + 0.38 * s.beam.x;
      }
    };
    const seen = () => ({
      papers: order.current.flatMap((id) => {
        const one = spaces.current.find((there) => there?.id === id);
        return one ? [`${one.label} ${one.name}`.trim()] : [];
      }),
      bound: s.clip.x > 0.5,
      open: s.lid.x > 1,
    });
    hold.current = { move, seen };
    return () => {
      hold.current = NO_DESK;
    };
  }, [s, faces, hold]);

  // The canvas throws everything away by itself when the house goes. These were made here.
  useEffect(
    () => () => {
      for (const shape of Object.values(shapes)) shape.dispose();
      for (const { picture, paint } of faces) {
        picture.dispose();
        paint.dispose();
      }
      bright.dispose();
    },
    [shapes, faces, bright],
  );

  return (
    <>
      {faces.map((face, i) => (
        <group
          // biome-ignore lint/suspicious/noArrayIndexKey: a space on the desk is its number
          key={i}
          ref={(group) => {
            sheets.current[i] = group;
          }}
        >
          <mesh geometry={shapes.sheet} material={paint} castShadow receiveShadow />
          <mesh geometry={shapes.face} material={face.paint} position={[0, 0, 0.0162]} />
        </group>
      ))}
      <mesh
        ref={holder}
        geometry={shapes.clip}
        material={paint}
        position={[-0.24, 0.8, 0.19]}
        castShadow
      />
      <mesh ref={cover} geometry={shapes.lid} material={paint} position={HINGE} castShadow />
      <mesh
        ref={beam}
        geometry={shapes.light}
        material={bright}
        position={[HINGE[0], 0.43, 0.14]}
      />
    </>
  );
}

/** An empty space, and best one where nothing is still leaving. */
function freeSpace(all: readonly (PlacedPaper | null)[], s: HouseSprings): number {
  const empty = all.flatMap((there, i) => (there ? [] : [i]));
  return empty.find((i) => (s.papers[i]?.size.x ?? 1) < 0.01) ?? empty[0] ?? -1;
}

import { useEffect, useLayoutEffect, useMemo, useRef } from 'react';
import type { Group, Mesh } from 'three';
import { dialPicture, tickPicture } from '../faces';
import type { HouseSprings } from '../motion';
import { facePaint, type Paint } from '../paint';
import { type PostState, weigh } from '../post';
import { DIAL_AT, dialFace, hand, PARCEL_AT, parcel, plane, TICK_AT, tick } from './share';

/** What the house asks of its scale. */
export interface Scale {
  /** Puts everything where its spring is. The house calls it once for each frame. */
  move: (brightness: number) => void;
  /** What can be seen there, for the tests. */
  seen: () => { number: string; size: number; needle: number; stamped: boolean };
}

export const NO_SCALE: Scale = {
  move: () => {},
  seen: () => ({ number: '', size: 0, needle: 0, stamped: false }),
};

interface Props {
  post: PostState;
  springs: HouseSprings;
  paint: Paint;
  hold: { current: Scale };
  /** Asks for a frame. */
  draw: () => void;
}

/** What can move in the post room: the parcel with its tick, the needle and the paper plane. */
export function PostScale({ post, springs: s, paint, hold, draw }: Props) {
  const box = useRef<Group>(null);
  const stamp = useRef<Mesh>(null);
  const needle = useRef<Mesh>(null);
  const paper = useRef<Mesh>(null);
  const shapes = useMemo(
    () => ({ parcel: parcel(), hand: hand(), plane: plane(), dial: dialFace(), tick: tick() }),
    [],
  );
  const faces = useMemo(() => {
    const dial = dialPicture();
    const tick = tickPicture();
    return { dial, tick, dialPaint: facePaint(dial.texture), tickPaint: facePaint(tick.texture) };
  }, []);
  const number = useRef('');
  const isFirst = useRef(true);

  useEffect(() => {
    const now = weigh(post);
    s.parcel.target = now.size;
    s.needle.target = now.needle;
    s.sent.target = now.stamped ? 1 : 0;
    if (isFirst.current) {
      for (const spring of [s.parcel, s.needle, s.sent]) spring.x = spring.target;
    }
    isFirst.current = false;
    number.current = `${now.number} ${now.unit}`.trim();
    faces.dial.show(now.number, now.unit, now.mark);
    draw();
  }, [post, s, faces, draw]);

  useLayoutEffect(() => {
    const move = (brightness: number) => {
      const sent = s.sent.x;
      box.current?.scale.setScalar(Math.max(0.01, s.parcel.x));
      if (stamp.current) {
        stamp.current.visible = sent > 0.01;
        // It comes down on the parcel, so it is large first.
        stamp.current.scale.setScalar(sent > 0.01 ? 1 + Math.max(0, 1 - sent) * 0.7 : 1);
      }
      if (needle.current) {
        const at = Math.min(1.02, Math.max(-0.02, s.needle.x));
        needle.current.rotation.z = -Math.PI * (0.8 + at * 1.4) - Math.PI / 2;
      }
      paper.current?.position.set(0.36 + sent * 0.12, 0.86 + sent * 0.05, 0.42 + sent * 0.62);
      paper.current?.rotation.set(0.35, -0.5 - sent * 0.5, 0.24 + sent * 0.12);
      const light = 0.12 + 0.42 * brightness;
      faces.dialPaint.emissiveIntensity = light;
      faces.tickPaint.emissiveIntensity = light;
    };
    const seen = () => ({
      ...{ number: number.current, size: s.parcel.x, needle: s.needle.x },
      stamped: s.sent.x > 0.5,
    });
    hold.current = { move, seen };
    return () => {
      hold.current = NO_SCALE;
    };
  }, [s, faces, hold]);

  // The canvas throws everything away by itself when the house goes. These were made here.
  useEffect(
    () => () => {
      for (const shape of Object.values(shapes)) shape.dispose();
      for (const one of Object.values(faces)) one.dispose();
    },
    [shapes, faces],
  );

  return (
    <>
      <group ref={box} position={PARCEL_AT} rotation={[0, 0.4, 0]}>
        <mesh geometry={shapes.parcel} material={paint} castShadow receiveShadow />
        <mesh ref={stamp} geometry={shapes.tick} material={faces.tickPaint} position={TICK_AT} />
      </group>
      <mesh geometry={shapes.dial} material={faces.dialPaint} position={DIAL_AT} />
      <mesh
        ref={needle}
        geometry={shapes.hand}
        material={paint}
        position={[DIAL_AT[0], DIAL_AT[1], DIAL_AT[2] + 0.01]}
      />
      <mesh ref={paper} geometry={shapes.plane} material={paint} castShadow />
    </>
  );
}

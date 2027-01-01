import { Canvas, useFrame, useThree } from '@react-three/fiber';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  Color,
  type DirectionalLight,
  type Group,
  type HemisphereLight,
  type Mesh,
  MeshStandardMaterial,
  PCFSoftShadowMap,
  type PerspectiveCamera,
  type PointLight,
  Vector3,
} from 'three';
import { useLargeScreen } from '../shell/useMedia';
import { stats } from '../stats';
import { type BeltFile, type Placed, placeOnBelt } from './belt';
import type { DeskState } from './desk';
import { arrowsPicture, cardPicture, groundEdge, redrawWithFonts } from './faces';
import type { HuntState } from './hunt';
import type { LearnState } from './learn';
import { copyMood, mixMood, moodOf } from './light';
import { CHIMNEY, INK, PLACES, ROOM } from './measures';
import { houseSprings, LAMP_RESTING } from './motion';
import { ground, summer, winter } from './outside';
import { facePaint, Paint, showPicture } from './paint';
import { BELT_SPACES, cardFace, DIAL, dialFace, ROOM_SHAPES } from './parts';
import type { PostState } from './post';
import { FrameWatch, onLargeScreen, startingSharpness, stepDown } from './quality';
import { card, GEARS, gear } from './rooms/convert';
import { FindBook, NO_LIBRARY } from './rooms/FindBook';
import { NO_DESK, OfficeDesk } from './rooms/OfficeDesk';
import { NO_SCALE, PostScale } from './rooms/PostScale';
import { NO_ATTIC, StudyBoard } from './rooms/StudyBoard';
import { type Season, TOOLS, type Tool } from './seasons';
import { shell } from './shell';
import { useShadowsAtRest } from './useShadowsAtRest';
import { LENS, LOOK_AT_HEIGHT, viewFor } from './view';

/** The house writes it, the air reads it. */
export interface Chimney {
  /** Where the smoke starts, in shares of the window. `null` while no house is drawn. */
  at: { x: number; y: number } | null;
  /** Air that stands still has to be painted again when the chimney is somewhere else. */
  moved: () => void;
}

export interface HouseProps {
  tool: Tool;
  season: Season;
  /** Rooms whose tool exists. The others stay dark. */
  built: readonly Tool[];
  files: readonly BeltFile[];
  /** The papers in the office. */
  desk: DeskState;
  /** The parcel on the scale in the post room. */
  post: PostState;
  /** The word on the open book in the library. */
  search: HuntState;
  /** The blackboard and the cards in the attic. */
  learn: LearnState;
  /** A job runs: the house ignores the pointer, so it draws nothing while the job works. */
  busy: boolean;
  still: boolean;
  /** Pixels on the right that the panel covers. */
  panel: number;
  chimney: { current: Chimney };
  onOpen: (tool: Tool) => void;
  /** The graphics driver has stopped, or works again. */
  onLost: (lost: boolean) => void;
}

/** How far the house turns to show each room. */
const FACING: Record<Tool, number> = {
  convert: 0.17,
  documents: 0.2,
  share: -0.2,
  find: -0.2,
  study: 0.12,
};
const DARK = { resting: 0, open: 0.13 };
/** Colour of the evening and of the day in a room without a lamp. */
const UNLIT = { winter: new Color('#959fc4'), summer: new Color('#a3a8bd') };
const KEY_BEHIND = new Vector3(3.2, 5.4, -5.5);
const KEY_IN_FRONT = new Vector3(-4.2, 6.4, 5.2);
const BELT_TOP = 0.551;

export function House(props: HouseProps) {
  const drag = useRef<{ x: number; angle: number; moved: number } | null>(null);
  const [sharpness, setSharpness] = useState(() => startingSharpness(window.devicePixelRatio));
  const isLarge = useLargeScreen();
  const [model] = useState(() => makeModel(props.season, props.tool));
  const { angle, pointerX, pointerY } = model.springs;

  const down = (event: React.PointerEvent) => {
    drag.current = { x: event.clientX, angle: angle.target, moved: 0 };
  };
  const move = (event: React.PointerEvent) => {
    if (drag.current) {
      const by = event.clientX - drag.current.x;
      drag.current.moved = Math.max(drag.current.moved, Math.abs(by));
      angle.target = drag.current.angle + by * 0.008;
      model.draw();
    } else if (!props.still && !props.busy) {
      pointerX.target = (event.clientX / window.innerWidth) * 2 - 1;
      pointerY.target = 1 - (event.clientY / window.innerHeight) * 2;
      model.draw();
    }
  };
  const up = () => {
    drag.current = null;
  };

  return (
    <div
      className="house"
      aria-hidden="true"
      onPointerDown={down}
      onPointerMove={move}
      onPointerUp={up}
      onPointerLeave={up}
    >
      <Canvas
        frameloop="demand"
        dpr={isLarge ? onLargeScreen(sharpness) : sharpness}
        shadows={{ type: PCFSoftShadowMap }}
        gl={{ alpha: true, antialias: true, powerPreference: 'low-power' }}
        camera={{ fov: LENS, near: 0.1, far: 60 }}
      >
        <Valley {...props} model={model} onSlow={() => setSharpness(stepDown)} />
      </Canvas>
    </div>
  );
}

type Model = ReturnType<typeof makeModel>;

/** Everything that is made once and then only moved. */
function makeModel(season: Season, tool: Tool) {
  const springs = houseSprings();
  springs.season.x = springs.season.target = season === 'summer' ? 1 : 0;
  const now = moodOf(tool, season);
  return {
    springs,
    /** Asks for a frame. The canvas fills it in as soon as it exists. */
    draw: () => {},
    mood: { now, from: copyMood(now), to: copyMood(now), name: `${tool} in ${season}` },
    paint: {
      shell: new Paint(),
      winter: new Paint({ roughness: 0.95, emissive: '#9fb2dc', emissiveIntensity: 0.13 }),
      summer: new Paint(),
      field: new MeshStandardMaterial({
        roughness: 1,
        transparent: true,
        alphaMap: groundEdge(),
        depthWrite: false,
      }),
      rooms: Object.fromEntries(TOOLS.map((t) => [t, new Paint()])) as Record<Tool, Paint>,
      arrows: facePaint(arrowsPicture()),
      cards: Array.from({ length: BELT_SPACES }, () => facePaint(cardPicture('JPG', INK))),
    },
    shapes: {
      ground: ground(),
      shell: shell(),
      winter: winter(),
      summer: summer(),
      rooms: Object.fromEntries(TOOLS.map((t) => [t, ROOM_SHAPES[t]()])) as Record<
        Tool,
        ReturnType<typeof shell>
      >,
      gears: GEARS.map((g) => ({ ...g, shape: gear(g) })),
      card: card(),
      cardFace: cardFace(),
      dial: dialFace(),
    },
    /** Which file stands on which space of the belt. */
    belt: new Array<Placed | null>(BELT_SPACES).fill(null),
  };
}

function Valley({
  model,
  tool,
  season,
  built,
  files,
  desk,
  post,
  search,
  learn,
  busy,
  still,
  panel,
  chimney,
  onOpen,
  onLost,
  onSlow,
}: HouseProps & { model: Model; onSlow: () => void }) {
  const { springs: s, paint, shapes, mood } = model;
  const nextFrame = useThree((state) => state.invalidate);
  const invalidate = useCallback(() => {
    stats.house.asked = true;
    nextFrame();
  }, [nextFrame]);

  const turning = useRef<Group>(null);
  const house = useRef<Group>(null);
  const snow = useRef<Mesh>(null);
  const leaves = useRef<Mesh>(null);
  const rooms = useRef<Partial<Record<Tool, Group>>>({});
  const gears = useRef<(Mesh | null)[]>([]);
  const arrows = useRef<Mesh>(null);
  const cards = useRef<(Group | null)[]>([]);
  const office = useRef(NO_DESK);
  const scale = useRef(NO_SCALE);
  const library = useRef(NO_LIBRARY);
  const attic = useRef(NO_ATTIC);
  const key = useRef<DirectionalLight>(null);
  const fill = useRef<DirectionalLight>(null);
  const sky = useRef<HemisphereLight>(null);
  const spill = useRef<PointLight>(null);
  const watch = useMemo(() => new FrameWatch(), []);
  const shadows = useShadowsAtRest(key);
  const smoke = useMemo(() => new Vector3(), []);

  // The camera comes in once, and the drawn words are drawn again when the fonts are there.
  useEffect(() => {
    model.draw = invalidate;
    s.arrive.target = 0;
    invalidate();
    redrawWithFonts().then(() => invalidate());
  }, [model, s, invalidate]);

  const canvas = useThree((state) => state.gl.domElement);
  useEffect(() => {
    const tell = ({ type }: Event) => {
      const lost = type === 'webglcontextlost';
      if (lost) chimney.current.at = null;
      chimney.current.moved();
      onLost(lost);
      invalidate();
    };
    canvas.addEventListener('webglcontextlost', tell);
    canvas.addEventListener('webglcontextrestored', tell);
    return () => {
      canvas.removeEventListener('webglcontextlost', tell);
      canvas.removeEventListener('webglcontextrestored', tell);
      chimney.current.at = null;
      chimney.current.moved();
    };
  }, [canvas, onLost, invalidate, chimney]);

  // A tool was chosen: its room slides out, its lamp goes on and the house turns to show it.
  useEffect(() => {
    for (const name of TOOLS) {
      const room = s.rooms[name];
      const open = name === tool;
      const lamp = built.includes(name) ? { resting: LAMP_RESTING, open: 1 } : DARK;
      room.out.target = open ? 1 : 0;
      room.glow.target = open ? lamp.open : lamp.resting;
      room.hover.target = 0;
    }
    s.angle.target = FACING[tool];
    invalidate();
  }, [tool, built, s, invalidate]);

  useEffect(() => {
    const name = `${tool} in ${season}`;
    if (mood.name === name) return;
    mood.name = name;
    mood.from = copyMood(mood.now);
    mood.to = moodOf(tool, season);
    s.light.x = 0;
    s.light.target = 1;
    invalidate();
  }, [tool, season, mood, s, invalidate]);

  useEffect(() => {
    const target = season === 'summer' ? 1 : 0;
    if (s.season.target === target) return;
    s.season.target = target;
    s.squash.v = 1.6;
    invalidate();
  }, [season, s, invalidate]);

  // Files come, ride through the machine and leave.
  const working = files.filter((f) => f.state === 'working').length;
  const placed = useMemo(() => placeOnBelt(files), [files]);
  const seen = useRef({ working: 0, waiting: 0 });
  useEffect(() => {
    const { belt } = model;
    for (const [space, card] of belt.entries()) {
      if (card && !placed.some((p) => p.id === card.id)) {
        belt[space] = null;
        const spring = s.cards[space];
        if (spring) spring.size.target = 0;
      }
    }
    for (const p of placed) {
      let space = belt.findIndex((card) => card?.id === p.id);
      if (space < 0) {
        space = belt.indexOf(null);
        const spring = s.cards[space];
        if (!spring) continue;
        // A new file slides in from outside on the left.
        spring.x.x = p.x < 0 ? -1.1 : p.x;
        spring.z.x = p.z;
        spring.size.x = p.x < 0 ? 0.4 : 0;
      }
      const spring = s.cards[space];
      const face = paint.cards[space];
      if (!spring || !face) continue;
      belt[space] = p;
      spring.x.target = p.x;
      spring.z.target = p.z;
      spring.size.target = 1;
      showPicture(face, cardPicture(p.label, p.colour));
    }
    const waiting = files.length;
    if (working > seen.current.working) {
      s.turn.target += Math.PI * 2;
      s.rooms.convert.glow.v = 4;
      s.squash.v = 1.4;
    } else if (working < seen.current.working) {
      s.turn.target += Math.PI / 2;
    } else if (waiting > seen.current.waiting) {
      s.squash.v = 1.6;
    } else if (waiting === 0 && seen.current.waiting > 0) {
      s.hop.v = 0.4;
    }
    seen.current = { working, waiting };
    invalidate();
  }, [placed, files, working, model, paint, s, invalidate]);

  useEffect(() => {
    if (busy) {
      s.pointerX.target = 0;
      s.pointerY.target = 0;
      for (const name of TOOLS) s.rooms[name].hover.target = 0;
      invalidate();
    }
  }, [busy, s, invalidate]);

  useFrame(({ gl, camera, size }, seconds) => {
    if (still) s.springs.jump();
    const moving = !still && s.springs.step(seconds);
    // The shadows are a third of the work, and during a job the encoder needs the same chip. Two
    // frames late is nothing that anybody sees.
    gl.shadowMap.autoUpdate = !busy;
    const shadowsAreGone = shadows.drawn(gl);
    if (busy) {
      gl.shadowMap.needsUpdate = !moving || shadowsAreGone || stats.house.frames % 3 === 0;
    }

    const t = Math.min(1, Math.max(0, s.light.x));
    const summerness = Math.min(1, Math.max(0, s.season.x));
    mixMood(mood.now, mood.from, mood.to, t);
    const light = mood.now;

    if (key.current && fill.current && sky.current) {
      key.current.color.copy(light.key);
      key.current.intensity = light.keyPower;
      key.current.position.lerpVectors(KEY_BEHIND, KEY_IN_FRONT, summerness);
      fill.current.intensity = light.fillPower;
      sky.current.color.copy(light.sky);
      sky.current.groundColor.copy(light.ground);
      sky.current.intensity = light.skyPower * 1.5;
    }
    paint.field.color.copy(light.field);
    paint.field.emissive.copy(light.field).multiplyScalar(0.2);
    paint.shell.glow.value = light.lamps * 0.95;

    for (const name of TOOLS) {
      const { out, hover, glow } = s.rooms[name];
      const group = rooms.current[name];
      if (group) group.position.z = out.x * 0.7 + hover.x * 0.1;
      const brightness = Math.max(0, (glow.x + hover.x * 0.25) * light.lamps);
      paint.rooms[name].glow.value = brightness * 1.32;
      if (!built.includes(name)) {
        paint.rooms[name].color.lerpColors(UNLIT.winter, UNLIT.summer, summerness);
      }
      if (name === 'convert') {
        const faces = 0.12 + 0.42 * brightness;
        paint.arrows.emissiveIntensity = faces;
        for (const face of paint.cards) face.emissiveIntensity = faces;
      }
      if (name === 'documents') office.current.move(brightness);
      if (name === 'share') scale.current.move(brightness);
      if (name === 'find') library.current.move(brightness);
      if (name === 'study') attic.current.move(brightness);
    }
    const [x, y] = PLACES[tool];
    if (spill.current) {
      spill.current.position.set(x, y + 0.45, 1.5 + s.rooms[tool].out.x * 0.5);
      spill.current.intensity = Math.max(0, s.rooms[tool].glow.x - 0.3) * light.lamps * 4.2;
    }

    if (snow.current && leaves.current) {
      snow.current.visible = summerness < 0.99;
      snow.current.position.y = -summerness * 0.12;
      paint.winter.transparent = summerness > 0.01;
      paint.winter.opacity = 1 - summerness;
      leaves.current.visible = summerness > 0.01;
      leaves.current.scale.y = Math.max(0.001, summerness);
    }

    const [big, small] = gears.current;
    if (big) big.rotation.z = -s.turn.x * 0.6;
    if (small) small.rotation.z = (s.turn.x * 0.6 * 10) / 7 + 0.2;
    if (arrows.current) arrows.current.rotation.z = -s.turn.x;
    for (const [i, spring] of s.cards.entries()) {
      const group = cards.current[i];
      if (!group) continue;
      group.visible = spring.size.x > 0.01;
      group.scale.setScalar(Math.max(0.001, spring.size.x));
      group.position.set(spring.x.x, BELT_TOP, spring.z.x);
      group.rotation.set(-0.08, -Math.max(-0.3, Math.min(0.3, spring.x.x * 0.6)), 0);
    }

    if (turning.current) turning.current.rotation.y = s.angle.x + s.pointerX.x * 0.08;
    if (house.current) {
      const give = s.squash.x;
      house.current.scale.set(1 + give * 0.02, 1 - give * 0.026, 1 + give * 0.02);
      house.current.position.y = s.hop.x;
    }

    const { aside, back } = viewFor(size.width, size.height, panel);
    const away = s.arrive.x;
    camera.position.set(
      aside + s.pointerX.x * 0.12,
      2.7 + s.pointerY.x * 0.22 + away * 0.5,
      back - away * 2.2,
    );
    camera.lookAt(aside, LOOK_AT_HEIGHT, 0);
    if (house.current) {
      house.current.updateWorldMatrix(true, false);
      (camera as PerspectiveCamera).updateMatrixWorld();
      smoke
        .set(...CHIMNEY)
        .applyMatrix4(house.current.matrixWorld)
        .project(camera);
      const isNew = !chimney.current.at;
      chimney.current.at = { x: (smoke.x + 1) / 2, y: (1 - smoke.y) / 2 };
      if (isNew || still) chimney.current.moved();
    }

    if (stats.house.frames++ === 0) performance.mark('house');
    stats.house.asked = false;
    stats.house.light = mood.name;
    stats.house.moving = moving;
    stats.house.calls = gl.info.render.calls;
    stats.house.triangles = gl.info.render.triangles;
    stats.house.sharpness = gl.getPixelRatio();
    if (watch.add(seconds)) onSlow();
    if (moving) return invalidate();
    watch.pause();
    stats.house.desk = office.current.seen();
    stats.house.scale = scale.current.seen();
    stats.house.library = library.current.seen();
    stats.house.attic = attic.current.seen();
    stats.house.belt = s.cards.flatMap(({ x, size }, space) => {
      const { label = '', colour = '' } = model.belt[space] ?? {};
      return size.x > 0.01 ? [{ label, colour, x: x.x }] : [];
    });
  });

  const hover = (name: Tool, over: boolean) => {
    if (busy || still) return;
    s.rooms[name].hover.target = over && name !== tool ? 1 : 0;
    document.body.style.cursor = over ? 'pointer' : '';
    invalidate();
  };

  return (
    <>
      <directionalLight
        ref={key}
        castShadow
        shadow-mapSize={[1536, 1536]}
        shadow-camera-left={-5}
        shadow-camera-right={5}
        shadow-camera-top={5.5}
        shadow-camera-bottom={-3.5}
        shadow-radius={5}
        shadow-bias={-0.0006}
        shadow-normalBias={0.03}
      />
      <directionalLight ref={fill} color="#ffc98f" position={[7, 2.2, 6]} />
      <hemisphereLight ref={sky} />
      <mesh geometry={shapes.ground} material={paint.field} receiveShadow renderOrder={-1} />
      <group ref={turning} scale={0.87}>
        <group ref={house}>
          <pointLight ref={spill} color="#ffb25e" distance={4.5} decay={1.5} />
          <mesh geometry={shapes.shell} material={paint.shell} castShadow receiveShadow />
          <mesh
            ref={snow}
            geometry={shapes.winter}
            material={paint.winter}
            castShadow
            receiveShadow
          />
          <mesh
            ref={leaves}
            geometry={shapes.summer}
            material={paint.summer}
            castShadow
            receiveShadow
          />
          {TOOLS.map((name) => (
            <group
              key={name}
              position={[...PLACES[name], 0]}
              ref={(group) => {
                if (group) rooms.current[name] = group;
              }}
            >
              <mesh
                geometry={shapes.rooms[name]}
                material={paint.rooms[name]}
                castShadow
                receiveShadow
              />
              <mesh
                visible={false}
                position={[0, name === 'study' ? 0.45 : ROOM.height / 2, 0]}
                onPointerOver={(event) => {
                  event.stopPropagation();
                  hover(name, true);
                }}
                onPointerOut={() => hover(name, false)}
                onClick={(event) => {
                  event.stopPropagation();
                  if (event.delta < 6) onOpen(name);
                }}
              >
                <boxGeometry
                  args={
                    name === 'study'
                      ? [2.1, 1, ROOM.depth]
                      : [ROOM.width, ROOM.height, ROOM.depth + 0.2]
                  }
                />
              </mesh>
              {name === 'documents' && (
                <OfficeDesk
                  desk={desk}
                  springs={s}
                  paint={paint.rooms.documents}
                  hold={office}
                  draw={invalidate}
                />
              )}
              {name === 'share' && (
                <PostScale
                  post={post}
                  springs={s}
                  paint={paint.rooms.share}
                  hold={scale}
                  draw={invalidate}
                />
              )}
              {name === 'find' && (
                <FindBook
                  search={search}
                  springs={s}
                  paint={paint.rooms.find}
                  hold={library}
                  draw={invalidate}
                />
              )}
              {name === 'study' && (
                <StudyBoard
                  learn={learn}
                  springs={s}
                  paint={paint.rooms.study}
                  hold={attic}
                  draw={invalidate}
                />
              )}
              {name === 'convert' && (
                <>
                  {shapes.gears.map((g, i) => (
                    <mesh
                      key={g.teeth}
                      ref={(mesh) => {
                        gears.current[i] = mesh;
                      }}
                      geometry={g.shape}
                      material={paint.rooms.convert}
                      position={g.at}
                      castShadow
                      receiveShadow
                    />
                  ))}
                  <mesh
                    ref={arrows}
                    geometry={shapes.dial}
                    material={paint.arrows}
                    position={DIAL.at}
                  />
                  {paint.cards.map((face, i) => (
                    <group
                      // biome-ignore lint/suspicious/noArrayIndexKey: a space on the belt is its number
                      key={i}
                      ref={(group) => {
                        cards.current[i] = group;
                      }}
                    >
                      <mesh
                        geometry={shapes.card}
                        material={paint.rooms.convert}
                        castShadow
                        receiveShadow
                      />
                      <mesh geometry={shapes.cardFace} material={face} position={[0, 0, 0.0162]} />
                    </group>
                  ))}
                </>
              )}
            </group>
          ))}
        </group>
      </group>
    </>
  );
}

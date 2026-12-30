import { useEffect, useRef, useState } from 'react';
import type { Chimney } from '../scene/House';
import type { Air as Kind } from '../scene/seasons';
import { stats } from '../stats';
import { AirPainter } from './painter';
import { Rest } from './rest';

const FRAME = 32; // milliseconds: 30 frames a second at most
const FADE = 700; // milliseconds, the same as in the style sheet
const TOO_SLOW = 22; // frames a second
const FEWEST = 0.35;
/** Soft specks need no more points than a full HD screen has. Two larger layers cost much memory. */
const MOST_POINTS = 1920 * 1080;
const IN_A_ROW = 2; // slow seconds before there are fewer. The first ones are the page loading

interface Props {
  kind: Kind;
  busy: boolean;
  still: boolean;
  chimney: { readonly current: Chimney };
}

/** Snow, seeds or fireflies. It has its own loop, never wakes the house, and stops completely. */
export function Air({ kind, busy, still, chimney }: Props) {
  const far = useRef<HTMLCanvasElement>(null);
  const near = useRef<HTMLCanvasElement>(null);
  const latest = useRef({ busy, still });
  const wake = useRef(() => {});
  const [shown, setShown] = useState(kind);
  const showing = useRef(shown);

  useEffect(() => {
    latest.current = { busy, still };
    wake.current();
  }, [busy, still]);

  // The old air fades out, then the new one fades in.
  useEffect(() => {
    if (kind === shown) return;
    const later = setTimeout(() => setShown(kind), latest.current.still ? 0 : FADE);
    return () => clearTimeout(later);
  }, [kind, shown]);

  useEffect(() => {
    showing.current = shown;
    wake.current();
  }, [shown]);

  useEffect(() => {
    const canvases = [far.current, near.current];
    const [farPen, nearPen] = canvases.map((c) => c?.getContext('2d'));
    if (!farPen || !nearPen) return;
    const painter = new AirPainter(farPen, nearPen);
    const rest = new Rest(latest.current.still ? 0 : 1);
    let frame = 0;
    let last = 0;
    let second = { from: 0, frames: 0 };
    let slowSeconds = -IN_A_ROW;

    const paint = (seconds: number) => {
      painter.paint(showing.current, seconds, chimney.current.at);
      Object.assign(stats.air, { kind: showing.current, count: painter.count(showing.current) });
    };

    const step = (now: number) => {
      if (now - last < FRAME) {
        frame = requestAnimationFrame(step);
        return;
      }
      const seconds = Math.min(0.06, (now - last) / 1000);
      last = now;
      const flow = rest.step(seconds, now, {
        focused: document.hasFocus(),
        visible: !document.hidden,
        ...latest.current,
      });
      const before = performance.now();
      paint(seconds * flow);
      stats.air.scriptMs += performance.now() - before;
      stats.air.frames++;
      second.frames++;
      if (now - second.from > 1000) {
        const speed = (second.frames * 1000) / (now - second.from);
        slowSeconds = speed < TOO_SLOW ? slowSeconds + 1 : Math.min(0, slowSeconds);
        if (slowSeconds >= IN_A_ROW) {
          painter.share = Math.max(FEWEST, painter.share * 0.7);
          slowSeconds = 0;
        }
        second = { from: now, frames: 0 };
      }
      stats.air.moving = flow > 0;
      frame = flow > 0 ? requestAnimationFrame(step) : 0;
    };

    const start = () => {
      if (latest.current.still) {
        paint(0);
        return;
      }
      if (frame) return;
      last = performance.now() - FRAME;
      second = { from: last, frames: 0 };
      frame = requestAnimationFrame(step);
    };
    wake.current = start;
    chimney.current.moved = start;

    const touched = () => {
      rest.touch(performance.now());
      // During a job a movement of the mouse would draw the same picture once more.
      if (document.hasFocus() && !latest.current.busy) start();
    };
    let pointer = 0;
    const blown = (event: PointerEvent) => {
      painter.push(event.clientX - pointer);
      pointer = event.clientX;
    };
    const resize = () => {
      const { innerWidth, innerHeight } = window;
      painter.scale = Math.min(1, Math.sqrt(MOST_POINTS / (innerWidth * innerHeight)));
      for (const c of canvases) {
        if (!c) continue;
        c.width = Math.round(c.clientWidth * painter.scale);
        c.height = Math.round(c.clientHeight * painter.scale);
      }
      paint(0);
    };

    rest.touch(performance.now());
    resize();
    start();
    const events = ['pointermove', 'pointerdown', 'keydown', 'wheel', 'focus'] as const;
    for (const name of events) window.addEventListener(name, touched, { passive: true });
    window.addEventListener('pointermove', blown, { passive: true });
    document.addEventListener('visibilitychange', touched);
    window.addEventListener('resize', resize);
    return () => {
      cancelAnimationFrame(frame);
      for (const name of events) window.removeEventListener(name, touched);
      window.removeEventListener('pointermove', blown);
      document.removeEventListener('visibilitychange', touched);
      window.removeEventListener('resize', resize);
      wake.current = () => {};
    };
  }, [chimney]);

  const fading = kind !== shown;
  return (
    <div className="layers" aria-hidden="true">
      <canvas ref={far} className="air far" data-fading={fading} />
      <canvas ref={near} className="air near" data-fading={fading} />
    </div>
  );
}

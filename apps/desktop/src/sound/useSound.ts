import { useEffect, useRef, useState } from 'react';
import { Rest } from '../air/rest';
import type { Settings } from '../core/core';
import { noteFor, type Works } from '../jobs';
import { Sound } from './sound';

const TOUCHES = ['pointermove', 'pointerdown', 'keydown', 'wheel'] as const;

/** Wind outside and notes for the files, when the person has asked for sound. */
export function useSound(
  settings: Settings,
  busy: boolean,
  /** The work of each room. */
  ...rooms: readonly (readonly Works[])[]
): void {
  const { sound: on, volume, season } = settings;
  const [sound] = useState(() => new Sound());
  const [rest] = useState(() => new Rest(0));

  useEffect(() => {
    const apply = () => {
      const around = {
        focused: document.hasFocus(),
        visible: !document.hidden,
        busy,
        still: false,
      };
      sound.update({ on, volume, season, blows: rest.wanted(performance.now(), around) });
    };
    const touched = () => {
      rest.touch(performance.now());
      apply();
    };
    touched();
    if (!on) return;
    for (const name of TOUCHES) window.addEventListener(name, touched, { passive: true });
    window.addEventListener('focus', touched);
    window.addEventListener('blur', apply);
    document.addEventListener('visibilitychange', apply);
    // Nothing tells the app that somebody has left.
    const timer = setInterval(apply, 5000);
    return () => {
      for (const name of TOUCHES) window.removeEventListener(name, touched);
      window.removeEventListener('focus', touched);
      window.removeEventListener('blur', apply);
      document.removeEventListener('visibilitychange', apply);
      clearInterval(timer);
    };
  }, [sound, rest, on, volume, season, busy]);

  useEffect(() => () => sound.close(), [sound]);

  // Whoever turns it on, or changes how loud it is, hears it at once.
  const before = useRef({ on, volume, rooms });
  useEffect(() => {
    const was = before.current;
    before.current = { on, volume, rooms };
    if (on && !was.on) sound.ring('two');
    else if (volume !== was.volume) sound.ring('one');
    // Each room rings for its own work.
    const notes = rooms.map((room, i) => noteFor(was.rooms[i] ?? [], room));
    const note = notes.find((note) => note !== null);
    if (note) sound.ring(note);
  });
}

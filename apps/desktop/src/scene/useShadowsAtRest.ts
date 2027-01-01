import { type RefObject, useEffect, useMemo } from 'react';
import type { DirectionalLight, WebGLRenderer } from 'three';
import { stats } from '../stats';

/** Milliseconds without a frame. */
const REST = 3000;

/**
 * The picture of the shadows takes 19 MB on the graphics chip, and it is only needed to draw the next
 * frame. So it is given back while nothing moves, and three makes it again when something does.
 */
export function useShadowsAtRest(light: RefObject<DirectionalLight | null>) {
  const shadows = useMemo(() => {
    let timer = 0;
    let last = 0;
    let gl: WebGLRenderer | null = null;
    const look = () => {
      const left = last + REST - performance.now();
      timer = left > 0 ? window.setTimeout(look, left) : 0;
      const shadow = light.current?.shadow;
      if (timer || !shadow?.map) return;
      shadow.map.dispose();
      shadow.map = null;
      // Otherwise the chip would keep it until the next frame.
      gl?.getContext().flush();
      stats.house.shadows = false;
    };
    return {
      /** Called with every frame. True when the shadows have to be drawn again. */
      drawn: (now: WebGLRenderer): boolean => {
        gl = now;
        last = performance.now();
        timer ||= window.setTimeout(look, REST);
        stats.house.shadows = true;
        return !light.current?.shadow.map;
      },
      forget: () => {
        window.clearTimeout(timer);
        timer = 0;
      },
    };
  }, [light]);
  useEffect(() => shadows.forget, [shadows]);
  return shadows;
}

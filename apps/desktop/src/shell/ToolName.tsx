import type { MotionStyle } from 'motion/react';
import * as m from 'motion/react-m';
import { useLayoutEffect, useRef } from 'react';

const ROOM_AT_THE_SIDES = 90;

interface Props {
  name: string;
  panel: number;
  /** Colour of the shade behind it, if the sky is too bright there. */
  shade: string | undefined;
}

/** The very large word behind the house. It is as big as the free width or 27% of the height. */
export function ToolName({ name, panel, shade }: Props) {
  const word = useRef<HTMLHeadingElement>(null);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new name has a new width
  useLayoutEffect(() => {
    const resize = () => {
      const h1 = word.current;
      if (!h1) return;
      h1.style.fontSize = '100px';
      const free = window.innerWidth - panel - ROOM_AT_THE_SIDES + 28;
      const size = Math.min(window.innerHeight * 0.27, (100 * free) / h1.offsetWidth);
      h1.style.fontSize = `${size}px`;
    };
    resize();
    document.fonts.ready.then(resize);
    window.addEventListener('resize', resize);
    return () => window.removeEventListener('resize', resize);
  }, [name, panel]);

  return (
    <m.h1
      key={name}
      ref={word}
      className="tool-name"
      style={{ '--shade': shade && `rgb(${shade})` } as MotionStyle}
      initial={{ opacity: 0, transform: 'translateY(18px)' }}
      animate={{ opacity: 1, transform: 'none' }}
      transition={{ duration: 1.1, ease: [0.2, 0.8, 0.2, 1] }}
    >
      {name}
    </m.h1>
  );
}

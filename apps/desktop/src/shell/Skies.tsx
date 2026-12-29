import * as m from 'motion/react-m';
import { useEffect, useRef, useState } from 'react';
import { type Season, skyFile, type Tool } from '../scene/seasons';

const files = import.meta.glob<string>('../../../../design/skies/*.webp', {
  eager: true,
  query: '?url',
  import: 'default',
});
const address = (tool: Tool, season: Season) =>
  files[`../../../../design/skies/${skyFile(tool, season)}`] ?? '';

interface Sky {
  id: number;
  src: string;
}

/** The painted valley. The next picture is decoded first, then faded in over the last one. */
export function Skies({ tool, season }: { tool: Tool; season: Season }) {
  const [skies, setSkies] = useState<Sky[]>([]);
  const turn = useRef(0);

  useEffect(() => {
    const id = ++turn.current;
    const src = address(tool, season);
    const picture = new Image();
    picture.src = src;
    picture
      .decode()
      .catch(() => {})
      .then(() => {
        if (turn.current === id) setSkies((old) => [...old.slice(-1), { id, src }]);
      });
  }, [tool, season]);

  return (
    <div className="skies" aria-hidden="true">
      {skies.map((sky) => (
        <m.img
          key={sky.id}
          src={sky.src}
          alt=""
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          transition={{ duration: 1.6, ease: 'easeInOut' }}
          onAnimationComplete={() => setSkies((all) => all.filter((s) => s.id >= sky.id))}
        />
      ))}
    </div>
  );
}

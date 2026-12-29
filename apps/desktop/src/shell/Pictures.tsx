import * as m from 'motion/react-m';
import { useEffect, useRef, useState } from 'react';

interface Props {
  src: string;
  className: string;
  /** How long one fades into the next. */
  seconds: number;
}

interface Picture {
  id: number;
  src: string;
}

/** The next picture is decoded first, then faded in over the last one. */
export function Pictures({ src, className, seconds }: Props) {
  const [pictures, setPictures] = useState<Picture[]>([]);
  const turn = useRef(0);

  useEffect(() => {
    const id = ++turn.current;
    const picture = new Image();
    picture.src = src;
    picture
      .decode()
      .catch(() => {})
      .then(() => {
        if (turn.current === id) setPictures((old) => [...old.slice(-1), { id, src }]);
      });
  }, [src]);

  return (
    <div className={className} aria-hidden="true">
      {pictures.map((picture) => (
        <m.img
          key={picture.id}
          src={picture.src}
          alt=""
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          transition={{ duration: seconds, ease: 'easeInOut' }}
          onAnimationComplete={() => setPictures((all) => all.filter((p) => p.id >= picture.id))}
        />
      ))}
    </div>
  );
}

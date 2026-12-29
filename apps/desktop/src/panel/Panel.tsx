import * as m from 'motion/react-m';
import { useEffect, useRef } from 'react';
import { Sill } from './Sill';

interface Props {
  /** Changes when something else is shown. Then the content rises into place. */
  view: string;
  title: string;
  intro?: string;
  children?: React.ReactNode;
  /** Always in view, whatever is above it. One main button at most. */
  action?: React.ReactNode;
}

const RISE = { duration: 0.6, ease: [0.2, 0.8, 0.2, 1] } as const;

/** The warm window beside the house. All work happens in it. */
export function Panel({ view, title, intro, children, action }: Props) {
  const first = useRef(true);
  useEffect(() => {
    first.current = false;
  }, []);

  return (
    <section className="panel" aria-labelledby="panel-title">
      <Sill />
      {/* Read aloud when it changes. The visible title comes and goes with its view. */}
      <p className="for-ears" role="status">
        {title}
      </p>
      <m.div
        key={view}
        className="view"
        initial={first.current ? false : { opacity: 0, y: 12 }}
        animate={{ opacity: 1, y: 0 }}
        transition={RISE}
      >
        <div className="scroll">
          <h2 id="panel-title">{title}</h2>
          {intro && <p className="intro">{intro}</p>}
          {children}
        </div>
        {action && <div className="action">{action}</div>}
      </m.div>
    </section>
  );
}

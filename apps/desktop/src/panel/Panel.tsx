import * as m from 'motion/react-m';
import { useEffect, useRef } from 'react';
import { Sill } from './Sill';
import { useKeepFocus } from './useKeepFocus';

interface Props {
  /** Changes when something else is shown. Then the content rises into place. */
  view: string;
  title: string;
  /** Read aloud when it changes. The title, unless there is more to say. */
  aloud?: string;
  intro?: string;
  children?: React.ReactNode;
  /** Always in view, whatever is above it. One main button at most. */
  action?: React.ReactNode;
  /** For Esc, on pages that lie over a tool. */
  onClose?: () => void;
}

const RISE = { duration: 0.6, ease: [0.2, 0.8, 0.2, 1] } as const;

/** The warm window beside the house. All work happens in it. */
export function Panel({ view, title, aloud = title, intro, children, action, onClose }: Props) {
  const panel = useRef<HTMLElement>(null);
  useKeepFocus(panel);
  const first = useRef(true);
  useEffect(() => {
    first.current = false;
  }, []);

  useEffect(() => {
    if (!onClose) return;
    const press = (event: KeyboardEvent) => {
      // The Ctrl K box closes first.
      if (event.key !== 'Escape' || document.querySelector('dialog[open]')) return;
      onClose();
    };
    window.addEventListener('keydown', press);
    return () => window.removeEventListener('keydown', press);
  }, [onClose]);

  // Enter does the main action, when nothing else has the focus. It never stops work by accident.
  // Held down, it counts once: the button may say something else by then.
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      // The Ctrl K box may have used this key already.
      if (event.key !== 'Enter' || event.defaultPrevented) return;
      if (event.repeat) event.preventDefault();
      else if (document.activeElement === document.body) {
        panel.current?.querySelector<HTMLElement>('.main:not(.stop)')?.click();
      }
    };
    window.addEventListener('keydown', press);
    return () => window.removeEventListener('keydown', press);
  }, []);

  return (
    <section className="panel" ref={panel} aria-labelledby="panel-title">
      <Sill />
      {/* Always there, because only a change inside it is read. */}
      <p className="for-ears" role="status">
        {aloud}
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

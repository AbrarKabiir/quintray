import * as m from 'motion/react-m';
import { useEffect } from 'react';
import { createPortal } from 'react-dom';
import { useFrame } from './Frame';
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

/** The first panel is simply there. The next ones rise. */
let isFirst = true;

const RISE = { duration: 0.6, ease: [0.2, 0.8, 0.2, 1] } as const;

/** One page in the warm window beside the house. All work happens in it. */
export function Panel({ view, title, aloud = title, intro, children, action, onClose }: Props) {
  const { section, aloud: line } = useFrame();
  useKeepFocus(section);
  useEffect(() => {
    isFirst = false;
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
      else if (
        document.activeElement?.matches(
          'body, .offers input, .options input, .aim input, .name-parts input, .prints > *',
        )
      ) {
        // The main button may get the focus now, and the same key must not press it once more.
        event.preventDefault();
        section.current?.querySelector<HTMLElement>('.main:not(.stop)')?.click();
      }
    };
    window.addEventListener('keydown', press);
    return () => window.removeEventListener('keydown', press);
  }, [section]);

  return (
    <>
      {line && createPortal(aloud, line)}
      <m.div
        key={view}
        className="view"
        initial={isFirst ? false : { opacity: 0, transform: 'translateY(12px)' }}
        animate={{ opacity: 1, transform: 'none' }}
        transition={RISE}
      >
        <div className="scroll">
          <h2 id="panel-title">{title}</h2>
          {intro && <p className="intro">{intro}</p>}
          {children}
        </div>
        {action && <div className="action">{action}</div>}
      </m.div>
    </>
  );
}

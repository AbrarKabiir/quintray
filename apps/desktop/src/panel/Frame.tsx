import { createContext, type RefObject, useContext, useMemo, useRef, useState } from 'react';
import { Sill } from './Sill';

interface Frame {
  section: RefObject<HTMLElement | null>;
  /** What stands in here is read by screen readers when it changes. */
  aloud: HTMLElement | null;
}

const FrameContext = createContext<Frame>({ section: { current: null }, aloud: null });
export const useFrame = () => useContext(FrameContext);

/**
 * The window beside the house. It stays when the tool changes, and only what is in it is replaced.
 * A new line for screen readers would not be read, only a change in one that is there already.
 */
export function Frame({ children }: { children: React.ReactNode }) {
  const section = useRef<HTMLElement>(null);
  const [aloud, setAloud] = useState<HTMLElement | null>(null);
  const frame = useMemo(() => ({ section, aloud }), [aloud]);
  return (
    <section className="panel" ref={section} aria-labelledby="panel-title">
      <Sill />
      <p className="for-ears" role="status" ref={setAloud} />
      <FrameContext value={frame}>{children}</FrameContext>
    </section>
  );
}

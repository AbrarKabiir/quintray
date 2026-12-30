import { useEffect, useState } from 'react';

/** For a moment after the work has ended, a click was still meant for "Stop". */
export function useSettling(done: boolean): boolean {
  const [settled, setSettled] = useState(done);
  useEffect(() => {
    if (!done) return setSettled(false);
    const timer = setTimeout(() => setSettled(true), 400);
    return () => clearTimeout(timer);
  }, [done]);
  return done && !settled;
}

import { useSyncExternalStore } from 'react';

const wish = window.matchMedia('(prefers-reduced-motion: reduce)');

const listen = (changed: () => void) => {
  wish.addEventListener('change', changed);
  return () => wish.removeEventListener('change', changed);
};

/** True while Windows asks for reduced motion. The app follows a change at once. */
export const useStill = (): boolean => useSyncExternalStore(listen, () => wish.matches);

import { useSyncExternalStore } from 'react';

const narrow = window.matchMedia('(max-width: 1000px)');

const listen = (changed: () => void) => {
  narrow.addEventListener('change', changed);
  return () => narrow.removeEventListener('change', changed);
};

const WIDE = 392 + 28;
const NARROW = 330 + 18;

/** The strip on the right that belongs to the panel. The house and the tool name stay out of it. */
export const usePanelWidth = (): number =>
  useSyncExternalStore(listen, () => (narrow.matches ? NARROW : WIDE));

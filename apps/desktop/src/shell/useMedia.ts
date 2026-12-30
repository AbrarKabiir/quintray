import { useSyncExternalStore } from 'react';

function media(query: string) {
  const list = window.matchMedia(query);
  return {
    read: () => list.matches,
    listen: (changed: () => void) => {
      list.addEventListener('change', changed);
      return () => list.removeEventListener('change', changed);
    },
  };
}

const reduced = media('(prefers-reduced-motion: reduce)');
const narrow = media('(max-width: 1000px)');
const oneColumn = media('(max-width: 859px)');
const large = media('(min-width: 1921px), (min-height: 1081px)');

/** True while Windows asks for reduced motion. The app follows a change at once. */
export const useStill = () => useSyncExternalStore(reduced.listen, reduced.read);

/** With very large text there is no room beside the panel. The page becomes one column that scrolls. */
export const useOneColumn = () => useSyncExternalStore(oneColumn.listen, oneColumn.read);

/** Larger than full HD. */
export const useLargeScreen = () => useSyncExternalStore(large.listen, large.read);

const WIDE = 392 + 28;
const NARROW = 330 + 18;

/** The strip on the right that belongs to the panel. The house and the tool name stay out of it. */
export const usePanelWidth = (): number =>
  useSyncExternalStore(narrow.listen, narrow.read) ? NARROW : WIDE;

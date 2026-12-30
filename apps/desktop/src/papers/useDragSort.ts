import { type PointerEvent as Press, useCallback, useEffect, useRef } from 'react';

/** So far a finger or a mouse may tremble during a click. */
const TREMBLE = 6;
/** So near to the edge the list begins to roll, and so many pixels it goes in a millisecond. */
const EDGE = 48;
const SPEED = 0.8;
/** So much of the window the main button covers when the page is one column. */
const ACTION = 120;

/** What scrolls the list: the panel, or the whole page when it is one column. */
function scrollerOf(list: Element): Element | null {
  const scroll = list.closest('.scroll');
  const isOwn = scroll && getComputedStyle(scroll).overflowY !== 'visible';
  return isOwn ? scroll : document.scrollingElement;
}

/**
 * Before which item the pointer is, in reading order. Behind the last one it is their number.
 * The pulled item is always under the pointer, so it does not count.
 */
function placeAt(items: Element[], pulled: Element, x: number, y: number): number {
  const boxes = items.map((item) => item.getBoundingClientRect());
  const oneColumn = pulled.clientWidth * 2 > (pulled.parentElement?.clientWidth ?? 0);
  const at = boxes.findIndex(
    ({ top, bottom, left, right }, i) =>
      items[i] !== pulled &&
      (oneColumn ? y < (top + bottom) / 2 : y < top || (y < bottom && x < (left + right) / 2)),
  );
  return at < 0 ? items.length : at;
}

/**
 * Lets the items of a list be pulled to another place with the mouse. A finger scrolls instead,
 * and everything can be done with buttons and keys too. The browser's own way does not work here:
 * Tauri needs it for files. While something is pulled, only that one item is drawn anew.
 */
export function useDragSort(onDrop: (from: number, to: number) => void) {
  const stop = useRef<() => void>(undefined);
  const drop = useRef(onDrop);
  useEffect(() => {
    drop.current = onDrop;
  });
  useEffect(() => () => stop.current?.(), []);

  return useCallback((event: Press<HTMLElement>) => {
    const target = event.target as Element;
    const list = event.currentTarget;
    const items = [...list.children] as HTMLElement[];
    const from = items.findIndex((item) => item.contains(target));
    const item = items[from];
    if (event.button !== 0 || event.pointerType === 'touch' || !item || target.closest('button'))
      return;

    const scroll = scrollerOf(list);
    const [startX, startY] = [event.clientX, event.clientY];
    const startScroll = scroll?.scrollTop ?? 0;
    let [x, y] = [startX, startY];
    let to: number | null = null;
    let frame = 0;
    let last = 0;

    const show = () => {
      const scrolled = (scroll?.scrollTop ?? 0) - startScroll;
      item.style.transform = `translate(${x - startX}px, ${y - startY + scrolled}px)`;
      to = placeAt(items, item, x, y);
      for (const [i, one] of items.entries()) {
        const mark = i === to ? 'before' : i === to - 1 ? 'after' : null;
        if (mark) one.dataset.drop = mark;
        else delete one.dataset.drop;
      }
    };
    const near = () => {
      if (!scroll) return 0;
      const isPage = scroll === document.scrollingElement;
      const box = isPage ? null : scroll.getBoundingClientRect();
      const [top, bottom] = [box?.top ?? 0, box?.bottom ?? window.innerHeight];
      if (y < top + EDGE) return scroll.scrollTop > 0 ? -SPEED : 0;
      if (y <= bottom - EDGE) return 0;
      // The pulled item makes the list longer, so its height does not say where it ends.
      const end = items.findLast((one) => one !== item)?.getBoundingClientRect().bottom ?? 0;
      return end > bottom - (isPage ? ACTION : 8) ? SPEED : 0;
    };
    const roll = (now: number) => {
      frame = 0;
      // After a pause it goes on where it was, and does not leap.
      const passed = last ? Math.min(50, now - last) : 0;
      last = now;
      const by = near();
      if (!by) {
        last = 0;
        return;
      }
      scroll?.scrollBy({ top: by * passed, behavior: 'instant' });
      show();
      frame = requestAnimationFrame(roll);
    };
    const move = (now: PointerEvent) => {
      [x, y] = [now.clientX, now.clientY];
      if (to === null) {
        if (Math.hypot(x - startX, y - startY) < TREMBLE) return;
        item.classList.add('pulled');
        list.classList.add('pulling');
      }
      show();
      frame ||= requestAnimationFrame(roll);
    };
    const end = () => {
      stop.current = undefined;
      cancelAnimationFrame(frame);
      item.classList.remove('pulled');
      item.style.transform = '';
      list.classList.remove('pulling');
      for (const one of items) delete one.dataset.drop;
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('pointercancel', end);
      window.removeEventListener('keydown', key, true);
    };
    const up = () => {
      const place = to;
      end();
      if (place === null) return;
      // The click that follows was no click.
      const swallow = (click: MouseEvent) => click.stopPropagation();
      window.addEventListener('click', swallow, { capture: true, once: true });
      setTimeout(() => window.removeEventListener('click', swallow, true));
      drop.current(from, place);
    };
    const key = (press: KeyboardEvent) => {
      if (press.key !== 'Escape' || to === null) return;
      press.stopPropagation();
      end();
    };
    stop.current = end;
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
    window.addEventListener('pointercancel', end);
    window.addEventListener('keydown', key, true);
  }, []);
}

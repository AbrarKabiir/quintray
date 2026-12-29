import { type RefObject, useEffect, useLayoutEffect, useRef } from 'react';

const CONTROLS = 'button, select, input, summary';

/**
 * When the control with the focus disappears, the browser drops the focus and the next Tab starts
 * at the top of the window. Here it goes to what took the control's place instead.
 */
export function useKeepFocus(area: RefObject<HTMLElement | null>): void {
  const last = useRef<{ control: Element; item: Element | null; place: number; row: number }>(null);

  useEffect(() => {
    const remember = ({ target }: FocusEvent) => {
      const control = target as Element;
      const item = control.closest('li');
      const place = item ? [...item.querySelectorAll(CONTROLS)].indexOf(control) : 0;
      const row = item?.parentElement ? [...item.parentElement.children].indexOf(item) : 0;
      last.current = { control, item, place, row };
    };
    const element = area.current;
    element?.addEventListener('focusin', remember);
    return () => element?.removeEventListener('focusin', remember);
  }, [area]);

  useLayoutEffect(() => {
    const was = last.current;
    if (!was || was.control.isConnected || document.activeElement !== document.body) return;
    const items = area.current?.querySelectorAll('li') ?? [];
    const item = was.item?.isConnected ? was.item : items[Math.min(was.row, items.length - 1)];
    const controls = (was.item && item?.querySelectorAll<HTMLElement>(CONTROLS)) || [];
    const next = controls[was.place] ?? controls[0];
    (next ?? area.current?.querySelector<HTMLElement>('.main'))?.focus();
  });
}

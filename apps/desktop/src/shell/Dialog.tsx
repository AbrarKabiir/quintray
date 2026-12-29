import { type ReactNode, type RefObject, useLayoutEffect, useRef } from 'react';

interface Props {
  className: string;
  label: string;
  children: ReactNode;
  onClose: () => void;
  box?: RefObject<HTMLDialogElement | null>;
}

/** A question in front of everything else. The first thing in it that can have the focus gets it. */
export function Dialog({ className, label, children, onClose, box }: Props) {
  const own = useRef<HTMLDialogElement>(null);
  const dialog = box ?? own;

  const focused = useRef<Element>(null);

  // Closing it, and not only taking it away, gives the focus back to where it was.
  useLayoutEffect(() => {
    const shown = dialog.current;
    shown?.showModal();
    // During development React runs each effect twice, some time after the box has appeared.
    if (focused.current instanceof HTMLElement) focused.current.focus();
    return () => {
      focused.current = document.activeElement;
      shown?.close();
    };
  }, [dialog]);

  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: Esc does the same as a click outside.
    <dialog
      ref={dialog}
      className={`dialog ${className}`}
      aria-label={label}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onClick={(event) => event.target === event.currentTarget && onClose()}
    >
      {children}
    </dialog>
  );
}

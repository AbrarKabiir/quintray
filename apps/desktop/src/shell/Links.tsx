import type { Aside } from '../App';

interface Props {
  open: Aside;
  onOpen: (aside: Aside) => void;
}

/** Two quiet links above the menu. A second press closes the page again. */
export function Links({ open, onOpen }: Props) {
  return (
    <nav aria-label="More" className="links">
      {(['history', 'settings'] as const).map((aside) => (
        <button
          key={aside}
          type="button"
          aria-pressed={open === aside}
          onClick={() => onOpen(open === aside ? null : aside)}
        >
          {aside === 'history' ? 'History' : 'Settings'}
        </button>
      ))}
    </nav>
  );
}

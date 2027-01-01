import type { Season } from '../scene/seasons';
import { greeting } from './greeting';
import { SeasonButtons } from './SeasonButtons';

interface Props {
  season: Season;
  onSeason: (season: Season) => void;
  onAsk: () => void;
  sound: boolean;
  onSound: (on: boolean) => void;
  /** "3 cards and 1 deadline today." Empty when there is nothing to do. */
  today: string;
}

export function Header({ season, onSeason, onAsk, sound, onSound, today }: Props) {
  const hello = greeting(new Date());
  return (
    <header className="header">
      <span className="hello">
        <span className="name">Quintray</span>
        <span className="greeting">
          {today ? `${hello}${hello.endsWith('?') ? '' : '.'} ${today}` : hello}
        </span>
      </span>
      <button
        type="button"
        className="pill"
        aria-haspopup="dialog"
        aria-keyshortcuts="Control+K"
        onClick={onAsk}
      >
        Do something <kbd>Ctrl K</kbd>
      </button>
      <button type="button" className="pill" aria-pressed={sound} onClick={() => onSound(!sound)}>
        Sound
      </button>
      <SeasonButtons season={season} onChange={onSeason} />
    </header>
  );
}

import type { Season } from '../scene/seasons';
import { greeting } from './greeting';
import { SeasonButtons } from './SeasonButtons';

interface Props {
  season: Season;
  onSeason: (season: Season) => void;
  onAsk: () => void;
  sound: boolean;
  onSound: (on: boolean) => void;
}

export function Header({ season, onSeason, onAsk, sound, onSound }: Props) {
  return (
    <header className="header">
      <span className="hello">
        <span className="name">Quintray</span>
        <span className="greeting">{greeting(new Date())}</span>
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

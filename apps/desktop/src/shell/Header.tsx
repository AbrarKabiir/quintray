import type { Season } from '../scene/seasons';
import { greeting } from './greeting';
import { SeasonButtons } from './SeasonButtons';

interface Props {
  season: Season;
  onSeason: (season: Season) => void;
  onAsk: () => void;
}

export function Header({ season, onSeason, onAsk }: Props) {
  return (
    <header className="header">
      <span className="name">Quintray</span>
      <span className="greeting">{greeting(new Date())}</span>
      <button type="button" className="pill" aria-haspopup="dialog" onClick={onAsk}>
        Do something <kbd>Ctrl K</kbd>
      </button>
      <SeasonButtons season={season} onChange={onSeason} />
    </header>
  );
}

import type { Season } from '../scene/seasons';
import { greeting } from './greeting';
import { SeasonButtons } from './SeasonButtons';

interface Props {
  season: Season;
  onSeason: (season: Season) => void;
}

export function Header({ season, onSeason }: Props) {
  return (
    <header className="header">
      <span className="name">Quintray</span>
      <span className="greeting">{greeting(new Date())}</span>
      <SeasonButtons season={season} onChange={onSeason} />
    </header>
  );
}

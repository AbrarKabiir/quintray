import { SEASONS, type Season } from '../scene/seasons';

const NAMES: Record<Season, string> = { winter: 'Winter', summer: 'Summer' };

const SYMBOLS: Record<Season, React.ReactNode> = {
  winter: (
    <path d="M12 2v20M3.3 7l17.4 10M20.7 7 3.3 17M9 3.6l3 2.6 3-2.6M9 20.4l3-2.6 3 2.6M3.4 11.2l3.7-1.3-.8-3.9M20.6 12.8l-3.7 1.3.8 3.9M20.6 11.2l-3.7-1.3.8-3.9M3.4 12.8l3.7 1.3-.8 3.9" />
  ),
  summer: (
    <>
      <circle cx="12" cy="12" r="4.4" />
      <path d="M12 1.8v3M12 19.2v3M1.8 12h3M19.2 12h3M4.8 4.8l2.1 2.1M17.1 17.1l2.1 2.1M19.2 4.8l-2.1 2.1M6.9 17.1l-2.1 2.1" />
    </>
  ),
};

interface Props {
  season: Season;
  onChange: (season: Season) => void;
}

/** A snowflake and a sun. */
export function SeasonButtons({ season, onChange }: Props) {
  return (
    <fieldset className="seasons" aria-label="Season">
      {SEASONS.map((name) => (
        <button
          key={name}
          type="button"
          aria-label={NAMES[name]}
          title={NAMES[name]}
          aria-pressed={name === season}
          onClick={() => onChange(name)}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            {SYMBOLS[name]}
          </svg>
        </button>
      ))}
    </fieldset>
  );
}

import { Pictures } from '../shell/Pictures';
import { pictureName, type Season, type Tool } from './seasons';

const files = import.meta.glob<string>('./still/*.webp', {
  eager: true,
  query: '?url',
  import: 'default',
});

/** Pictures of the house, for a PC that cannot draw it. `npm run still` takes them again. */
export function StillHouse({ tool, season }: { tool: Tool; season: Season }) {
  const src = files[`./still/${pictureName(tool, season)}`] ?? '';
  return <Pictures src={src} className="house-still" seconds={0.6} />;
}

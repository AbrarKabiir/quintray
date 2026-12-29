import { pictureName, type Season, type Tool } from '../scene/seasons';
import { Pictures } from './Pictures';

const files = import.meta.glob<string>('../../../../design/skies/*.webp', {
  eager: true,
  query: '?url',
  import: 'default',
});

/** The painted valley. */
export function Skies({ tool, season }: { tool: Tool; season: Season }) {
  const src = files[`../../../../design/skies/${pictureName(tool, season)}`] ?? '';
  return <Pictures src={src} className="skies" seconds={1.6} />;
}

import type { Format } from '../core/core';
import { facts } from '../core/formats';

/** A sheet with its type on it, like the ones on the belt. The name beside it says the same. */
export function Tile({ format }: { format: Format | null }) {
  const { kind, name } = format ? facts(format) : { kind: 'picture', name: '' };
  return (
    <i className={`tile ${kind}`} aria-hidden="true">
      {name}
    </i>
  );
}

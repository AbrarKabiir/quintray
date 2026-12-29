import type { Format, FormatFacts } from './core';
import table from './formats.json';

/** Written by `src-tauri/tests/same_formats.rs` from the list in Rust. Do not edit it here. */
const FACTS = new Map(table.map((facts) => [facts.id as Format, facts as FormatFacts]));

export const ALL: readonly Format[] = [...FACTS.keys()];

export function facts(format: Format): FormatFacts {
  const found = FACTS.get(format);
  if (!found) throw new Error(`no such format: ${format}`);
  return found;
}

export const nameOf = (format: Format): string => facts(format).name;

/** What a name promises. What a file really is, Rust finds out from its content. */
export function formatOfName(name: string): Format | null {
  const ending = name.split('.').pop()?.toLowerCase() as Format;
  return FACTS.has(ending) ? ending : null;
}

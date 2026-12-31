import type { Limit } from '../core/core';
import { ANY, inWords, read, same } from '../share/aim';

/** A limit while somebody writes it. */
export interface Row {
  key: number;
  name: string;
  text: string;
}

let keys = 0;
export const blank = (): Row => ({ key: ++keys, name: '', text: '' });
export const rowsOf = (limits: readonly Limit[]): Row[] =>
  limits.map((limit) => ({ ...blank(), name: limit.name, text: inWords(limit) }));

export const isBlank = ({ name, text }: Row): boolean => !name.trim() && !text.trim();

export interface Wrong {
  /** Of the row. */
  key: number;
  reason: string;
}

/** What was written, or the first thing that is wrong with it. The core looks at it once more. */
export function limitsOf(rows: readonly Row[]): { limits: Limit[] } | Wrong {
  const limits: Limit[] = [];
  const names = new Set<string>();
  for (const { key, ...row } of rows.filter((row) => !isBlank(row))) {
    const name = row.name.trim();
    if (!name) return { key, reason: 'This limit needs a name.' };
    if (names.has(name.toLowerCase())) return { key, reason: 'There is a limit with this name.' };
    names.add(name.toLowerCase());
    const aim = row.text.trim() ? read(row.text) : ANY;
    if (typeof aim === 'string') return { key, reason: aim };
    if (same(aim, ANY)) return { key, reason: `${name} needs a size or a width.` };
    limits.push({ name, ...aim });
  }
  return { limits };
}

/** What the new file may be at most. `null` means that it does not matter. */
export interface Aim {
  bytes: number | null;
  /** In pixels, for photos and videos. */
  width: number | null;
}

export const ANY: Aim = { bytes: null, width: null };
export const same = (a: Aim, b: Aim): boolean => a.bytes === b.bytes && a.width === b.width;

/** The same as in `crates/core/src/limits.rs`. */
const LEAST_BYTES = 10_000;
const LEAST_WIDTH = 16;
const MOST_BYTES = 1e12;

const UNITS = [
  [1e9, 'GB'],
  [1e6, 'MB'],
  [1e3, 'KB'],
] as const;

/** "1.25 GB". Exact, because a limit must not say less than it is. */
function amount(bytes: number): string {
  const [unit, name] = UNITS.find(([unit]) => bytes >= unit) ?? [1, 'bytes'];
  return `${bytes / unit} ${name}`;
}

export function inWords({ bytes, width }: Aim): string {
  const parts = [bytes === null ? '' : amount(bytes), width === null ? '' : `${width} px`];
  return parts.filter(Boolean).join(', ') || 'any size';
}

const HOW = 'Write a size, such as 10 MB, or a width, such as 1080 px.';

/** What somebody has written, or what is wrong with it. */
export function read(text: string): Aim | string {
  const written = text.trim().toLowerCase();
  if (/^any( size)?$/.test(written)) return ANY;
  let { bytes, width } = ANY;
  for (const part of written.split(',').map((part) => part.trim())) {
    const [, number, unit = ''] = /^(\d+(?:\.\d+)?)\s*([a-z ]*)$/.exec(part) ?? [];
    if (number === undefined) return HOW;
    if (/^(px|pixels?|wide|pixels? wide)$/.test(unit) && width === null) {
      width = Math.floor(Number(number));
      continue;
    }
    const times = { kb: 1e3, k: 1e3, '': 1e6, mb: 1e6, m: 1e6, gb: 1e9, g: 1e9 }[unit];
    if (times === undefined || bytes !== null) return HOW;
    bytes = Math.round(Number(number) * times);
  }
  if (bytes !== null && bytes < LEAST_BYTES) return 'No file is that small. 10 KB is the least.';
  if (width !== null && width < LEAST_WIDTH)
    return 'No picture is that narrow. 16 pixels are the least.';
  if (bytes !== null && bytes > MOST_BYTES)
    return 'That is more than any place takes. Write "any size" instead.';
  return { bytes, width };
}

// ---- the slider ----

/** Close together where the limits of real places are. */
const STEPS = [
  ...[100, 200, 300, 500].map((n) => n * 1e3),
  ...[1, 2, 3, 4, 5, 6, 8, 10, 12, 16, 20, 25, 30, 40, 50, 64, 80, 100].map((n) => n * 1e6),
  ...[150, 200, 300, 500, 1000, 2000].map((n) => n * 1e6),
];
/** The last place has no limit. */
export const LAST = STEPS.length;

export const aimAt = (step: number): Aim => ({ bytes: STEPS[step] ?? null, width: null });

export function stepOf({ bytes }: Aim): number {
  if (bytes === null) return LAST;
  return Math.max(
    0,
    STEPS.findLastIndex((step) => step <= bytes),
  );
}

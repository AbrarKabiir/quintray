import { type RefObject, useEffect, useState } from 'react';
import type { Core } from '../core/core';

/** So many pages are drawn in one go. Starting PDFium takes longer than drawing them. */
const TOGETHER = 12;
/** Twice as sharp as the small picture, for screens with small dots. */
const DPI = 30;

/** The pictures of the last PDF. They stay while somebody looks into another room. */
let kept: { of: number; pictures: ReadonlyMap<number, string> } = { of: 0, pictures: new Map() };

/**
 * Small pictures of the pages that can be seen, and of a few more. An item of the list says with
 * `data-page` which page it shows.
 */
export function usePictures(
  core: Core,
  key: number,
  path: string,
  list: RefObject<HTMLElement | null>,
): ReadonlyMap<number, string> {
  const [pictures, setPictures] = useState(() => (kept.of === key ? kept.pictures : new Map()));

  // biome-ignore lint/correctness/useExhaustiveDependencies: `list` is a ref
  useEffect(() => {
    let isOver = false;
    let works = false;
    const done = new Set([...kept.pictures.keys()].map((page) => Math.floor(page / TOGETHER)));
    if (kept.of !== key) {
      kept = { of: key, pictures: new Map() };
      setPictures(kept.pictures);
      done.clear();
    }
    // The newest wish is at the end and comes first: the others may be out of sight again.
    let wanted: number[] = [];

    const draw = async () => {
      if (works) return;
      works = true;
      for (let part = wanted.pop(); part !== undefined && !isOver; part = wanted.pop()) {
        const first = part * TOGETHER;
        const drawn = await core.drawPages(path, first, TOGETHER, DPI);
        if (isOver) return;
        const all = new Map(kept.pictures);
        for (const [i, picture] of drawn.entries()) all.set(first + i, picture);
        kept = { of: key, pictures: all };
        setPictures(all);
      }
      works = false;
    };
    const seen = new IntersectionObserver(
      (entries) => {
        for (const { isIntersecting, target } of entries) {
          const part = Math.floor(Number((target as HTMLElement).dataset.page) / TOGETHER);
          if (!isIntersecting || done.has(part)) continue;
          done.add(part);
          wanted = [...wanted, part];
        }
        void draw();
      },
      { root: list.current?.closest('.scroll') ?? null, rootMargin: '300px 0px' },
    );
    for (const item of list.current?.children ?? []) seen.observe(item);
    return () => {
      isOver = true;
      seen.disconnect();
    };
  }, [core, key, path]);

  return pictures;
}

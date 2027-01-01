import { useCallback, useEffect, useRef, useState } from 'react';
import type { Card, CardPlace, Cards, CardWords, Core } from '../core/core';
import { howTyped } from './study';

/** So many cards are shown first, and so many more each time. */
const FIRST = 40;

/** A card that is written now. `id` is null for a new one. */
export interface Draft {
  id: number | null;
  front: string;
  back: string;
  working: string;
  /** With commas, as somebody writes them. */
  tags: string;
  typed: boolean;
  /** Where it comes from, for a card from a page that was found. */
  place: (CardPlace & { name: string; words: string }) | null;
}

const EMPTY: Draft = {
  ...{ id: null, front: '', back: '', working: '', tags: '', typed: false, place: null },
};

const draftOf = ({ id, words }: Card): Draft => ({
  ...{ id, front: words.front, back: words.back, working: words.working, place: null },
  ...{ tags: words.tags.join(', '), typed: words.typed !== null },
});

export const wordsOf = (draft: Draft): CardWords => ({
  ...{ front: draft.front, back: draft.back, working: draft.working },
  tags: draft.tags
    .split(',')
    .map((tag) => tag.trim())
    .filter(Boolean),
  typed: draft.typed ? howTyped(draft.back) : null,
});

/** All cards, and the one that is written now. `onChange` hears of everything that is new. */
export function useCards(core: Core, onChange: () => void) {
  const [asked, setAsked] = useState('');
  const [most, setMost] = useState(FIRST);
  const [list, setList] = useState<Cards | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [problem, setProblem] = useState('');
  /** The card that was deleted last, until something else is done. */
  const [deleted, setDeleted] = useState<number | null>(null);

  // An answer that was asked for earlier may come later. Only the last one counts.
  const last = useRef(0);
  const read = useCallback(async () => {
    last.current += 1;
    const mine = last.current;
    try {
      const list = await core.cards(asked, 0, most);
      if (mine === last.current) setList(list);
    } catch (error) {
      if (mine === last.current) setProblem(String(error));
    }
  }, [core, asked, most]);
  useEffect(() => void read(), [read]);

  /** False when it did not work. The reason is on the page then. */
  const change = async (work: () => Promise<unknown>): Promise<boolean> => {
    try {
      await work();
    } catch (error) {
      setProblem(String(error));
      return false;
    }
    setProblem('');
    void read();
    onChange();
    return true;
  };

  const isSaving = useRef(false);
  const does = {
    search: (asked: string) => {
      setAsked(asked);
      setMost(FIRST);
    },
    more: () => setMost((now) => Math.min(200, now * 2)),
    begin: (part: Partial<Draft> = {}) => {
      setProblem('');
      setDeleted(null);
      setDraft({ ...EMPTY, ...part });
    },
    edit: (card: Card) => {
      setProblem('');
      setDeleted(null);
      setDraft(draftOf(card));
    },
    write: (part: Partial<Draft>) => {
      setProblem('');
      setDraft((now) => now && { ...now, ...part });
    },
    leave: () => {
      setProblem('');
      setDraft(null);
    },
    /** True when the card is there. */
    save: async (): Promise<boolean> => {
      if (!draft || isSaving.current) return false;
      isSaving.current = true;
      const { id, place } = draft;
      const words = wordsOf(draft);
      const from = place && { path: place.path, spot: place.spot, asked: place.asked };
      const saved = await change(() =>
        id === null ? core.addCard(words, from) : core.changeCard(id, words),
      );
      isSaving.current = false;
      if (saved) setDraft(null);
      return saved;
    },
    remove: async (id: number) => {
      if (!(await change(() => core.deleteCard(id)))) return;
      setDraft(null);
      setDeleted(id);
    },
    bringBack: async () => {
      if (deleted !== null && (await change(() => core.bringBackCard(deleted)))) setDeleted(null);
    },
    read,
  };
  return { asked, list, draft, problem, deleted, does };
}

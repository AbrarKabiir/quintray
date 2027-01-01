import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { Card, Core, Deadline, StudyDay } from '../core/core';
import type { Shown } from '../find/useFind';
import { fromCalendar, fromCards } from './bring';
import { type Grade, isoOf } from './study';
import { type Draft, useCards } from './useCards';
import { usePractice } from './usePractice';

export type StudyPage = 'today' | 'cards' | 'practise' | 'deadlines';

/** The answer of the card is shown. */
export interface Turned {
  /** What was typed, and whether it is right. `null` for a card that is only turned over. */
  said: string;
  right: boolean | null;
}

/** The cards of today once more, only to look at them. */
export interface Again {
  cards: Card[];
  at: number;
  turned: boolean;
}

const isCalendar = (path: string) => /\.ics$/i.test(path);
const isText = (path: string) => /\.(txt|csv|tsv)$/i.test(path);

/** The attic: the cards of today, all cards, practice and deadlines. */
export function useStudy(core: Core, onOpen: () => void) {
  const [day, setDay] = useState<StudyDay | null>(null);
  const [dates, setDates] = useState<Deadline[]>([]);
  const [page, setPage] = useState<StudyPage>('today');
  const [said, setSaid] = useState('');
  const [turned, setTurned] = useState<Turned | null>(null);
  const [again, setAgain] = useState<Again | null>(null);
  const [shown, setShown] = useState<Shown | null>(null);
  const [note, setNote] = useState('');
  /** What went wrong with the last thing that was done. */
  const [problem, setProblem] = useState('');
  /** Why the cards cannot be read. It stays until they can be. */
  const [unread, setUnread] = useState('');
  /** The deadline that was left out last, until something else is done. */
  const [leftOut, setLeftOut] = useState<number | null>(null);

  const asks = day?.asks ?? null;
  const asked = useRef(asks?.card.id);
  /** Another card has another answer. The same one stays as it is, turned or not. */
  const show = useCallback((day: StudyDay) => {
    setDay(day);
    if (day.asks?.card.id === asked.current) return;
    asked.current = day.asks?.card.id;
    setTurned(null);
    setSaid('');
  }, []);

  const read = useCallback(async () => {
    try {
      show(await core.studyDay());
      setDates(await core.deadlines());
      setUnread('');
    } catch (error) {
      setUnread(String(error));
    }
  }, [core, show]);
  // Meanwhile a new day may have begun, or the command line has made a card.
  useEffect(() => {
    void read();
    const comeBack = () => void read();
    window.addEventListener('focus', comeBack);
    return () => window.removeEventListener('focus', comeBack);
  }, [read]);

  const cards = useCards(core, read);
  const practice = usePractice(core, () => {
    void read();
    void cards.does.read();
  });

  /** One thing at a time, so that a second press never answers the next card. */
  const isBusy = useRef(false);
  const alone = async (work: () => Promise<void>) => {
    if (isBusy.current) return;
    isBusy.current = true;
    try {
      await work();
      setProblem('');
    } catch (error) {
      setProblem(String(error));
    }
    isBusy.current = false;
  };

  const go = (page: StudyPage) => {
    setPage(page);
    setNote('');
    setProblem('');
    setLeftOut(null);
    setAgain(null);
    setShown(null);
    cards.does.leave();
    if (page === 'practise' && !practice.exercise) practice.does.choose(practice.topic);
  };
  const { begin, read: readCards } = cards.does;

  /** Takes cards and calendars. False when there are none among these files. */
  const bring = (paths: string[]): boolean => {
    const known = paths.filter((path) => isCalendar(path) || isText(path));
    if (known.length === 0) return false;
    onOpen();
    go(known.some(isCalendar) ? 'deadlines' : 'cards');
    void alone(async () => {
      const told: string[] = [];
      try {
        for (const path of known) {
          told.push(
            isCalendar(path)
              ? fromCalendar(await core.importDeadlines(path))
              : fromCards(await core.importCards(path)),
          );
        }
      } finally {
        setNote(told.join(' '));
        await read();
        void readCards();
      }
    });
    return true;
  };

  const does = {
    go,
    bring,
    tell: setNote,
    /** Asked for from the Ctrl K box. */
    want: (page: StudyPage | 'new-card') => {
      onOpen();
      go(page === 'new-card' ? 'cards' : page);
      if (page === 'new-card') begin();
    },
    /** A card from a page of the library. */
    newCard: (part: Partial<Draft>) => {
      onOpen();
      go('cards');
      begin(part);
    },
    write: setSaid,
    turn: () =>
      alone(async () => {
        if (!asks || turned) return;
        const { id, words } = asks.card;
        setNote('');
        if (!words.typed) return setTurned({ said: '', right: null });
        const typed = said.trim();
        setTurned({ said: typed, right: typed !== '' && (await core.compare(id, typed)) });
      }),
    grade: (grade: Grade) =>
      alone(async () => {
        if (!asks || !turned) return;
        setNote('');
        const next = await core.answerCard(asks.card.id, grade);
        // The same card can come again at once, and then it is a new question all the same.
        asked.current = undefined;
        show(next);
      }),
    takeBack: () =>
      alone(async () => {
        asked.current = undefined;
        show(await core.takeBack());
      }),
    onceMore: () =>
      alone(async () => {
        const cards = await core.answeredToday();
        if (cards.length > 0) setAgain({ cards, at: 0, turned: false });
      }),
    /** The next side: the answer, the next card, or the end. */
    goOn: () =>
      setAgain((now) => {
        if (!now) return null;
        if (!now.turned) return { ...now, turned: true };
        return now.at + 1 < now.cards.length ? { ...now, at: now.at + 1, turned: false } : null;
      }),
    enough: () => setAgain(null),
    /** The page that a card came from. */
    toPage: ({ id, from }: Card) =>
      alone(async () => {
        const page = await core.cardPage(id);
        if (!page || page.is === 'gone') {
          return setNote(
            `${from?.name ?? 'The file'} is not in the folders that Quintray searches any more.`,
          );
        }
        if (page.is === 'outside') {
          return setNote(`Find does not search the folder of ${page.name}, so it cannot be shown.`);
        }
        setNote(page.is === 'changed' ? 'This file has changed since you made the card.' : '');
        setShown({ path: page.path, name: page.name, spot: page.spot, asked: page.asked });
      }),
    fromPage: () => {
      setNote('');
      setShown(null);
    },
    openPage: async (path: string) => {
      const came = await core.openFound(path);
      setNote(
        came === 'file'
          ? ''
          : came === 'gone'
            ? 'It is not there any more.'
            : 'Opening this would run it, so you see its folder.',
      );
    },
    newADay: (newADay: number) =>
      alone(async () => {
        if (day && Number.isFinite(newADay)) show(await core.setAim({ ...day.aim, newADay }));
      }),
    chooseFiles: async () => {
      const paths = await core.chooseFiles('study');
      if (paths.length > 0 && !bring(paths)) {
        setNote('Quintray reads cards from text files, and deadlines from .ics files.');
      }
    },
    exportCards: async () => {
      const folder = await core.chooseFolder('cards');
      if (!folder) return;
      await alone(async () => {
        const path = await core.exportCards(folder);
        setNote('Saved. In Anki, choose “Import File”.');
        core.show(path);
      });
    },
    finish: (id: number, yes: boolean) =>
      alone(async () => {
        await core.finishDeadline(id, yes);
        setDates(await core.deadlines());
      }),
    leaveOut: (id: number, yes: boolean) =>
      alone(async () => {
        await core.leaveOutDeadline(id, yes);
        setLeftOut(yes ? id : null);
        setNote('');
        setDates(await core.deadlines());
      }),
    tryAgain: read,
  };

  const wall = isoOf(new Date());
  const dueToday = dates.filter(({ day, done, over }) => day === wall && !done && !over).length;
  const open = day?.open ?? 0;
  /** For the greeting. */
  const today = useMemo(() => ({ cards: open, deadlines: dueToday }), [open, dueToday]);
  return {
    ...{ core, day, dates, page, said, turned, again, shown, note, leftOut, today, wall },
    ...{ cards, practice, does, problem: unread || problem },
  };
}

export type Study = ReturnType<typeof useStudy>;

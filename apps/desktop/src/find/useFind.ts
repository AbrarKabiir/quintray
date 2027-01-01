import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { Added, Answer, Core, Hit, IndexNews, Searched, Spot } from '../core/core';
import type { HuntState } from '../scene/hunt';
import { lastPart } from '../words';
import { added, heard } from './find';

/** So many files are shown first, and so many more each time. */
const FIRST = 12;
const MOST = 200;
/** While files are read, the numbers on the page follow at most this often. */
const COUNT_AGAIN = 2000;

/** The place that is shown, and the words that were asked for then. */
export interface Shown {
  path: string;
  name: string;
  spot: Spot;
  asked: string;
}

interface Props {
  core: Core;
  /** Reading may use the battery too. */
  battery: boolean;
  onBattery: (yes: boolean) => void;
  onOpen: () => void;
}

/** The library: where it looks, what it reads now, and what somebody asks for. */
export function useFind({ core, battery, onBattery, onOpen }: Props) {
  const [searched, setSearched] = useState<Searched | null>(null);
  const [news, setNews] = useState<IndexNews>({ is: 'rest' });
  const [page, setPage] = useState<'search' | 'folders'>('search');
  const [asked, setAsked] = useState('');
  const [answer, setAnswer] = useState<{ to: string; found: Answer } | null>(null);
  const [most, setMost] = useState(FIRST);
  const [shown, setShown] = useState<Shown | null>(null);
  const [gone, setGone] = useState<ReadonlySet<string>>(new Set());
  const [note, setNote] = useState('');
  const [problem, setProblem] = useState('');

  const count = useCallback(() => void core.searched().then(setSearched), [core]);
  useEffect(count, [count]);

  // One question at a time. What was typed meanwhile is asked next, and the rest never.
  const wish = useRef<{ asked: string; most: number } | null>(null);
  const isAsking = useRef(false);
  const ask = useCallback(
    async (asked: string, most: number) => {
      wish.current = { asked, most };
      if (isAsking.current) return;
      isAsking.current = true;
      while (wish.current) {
        const now = wish.current;
        wish.current = null;
        try {
          const found = await core.search(now.asked, now.most);
          setAnswer({ to: now.asked, found });
          setProblem('');
        } catch (error) {
          setProblem(String(error));
        }
      }
      isAsking.current = false;
    },
    [core],
  );
  const now = useRef({ asked, most });
  useEffect(() => {
    now.current = { asked, most };
    if (asked.trim()) void ask(asked, most);
  }, [ask, asked, most]);

  const counted = useRef(0);
  useEffect(
    () =>
      core.onIndex((news) => {
        setNews(news);
        const isOver = news.is !== 'working';
        if (!isOver && performance.now() - counted.current < COUNT_AGAIN) return;
        counted.current = performance.now();
        count();
        // There may be more to find now, or less.
        const { asked, most } = now.current;
        if (isOver && asked.trim()) void ask(asked, most);
      }),
    [core, count, ask],
  );

  // Meanwhile a folder may have got another name, or the command line has read something.
  useEffect(() => {
    const comeBack = () => {
      count();
      const { asked, most } = now.current;
      if (asked.trim()) void ask(asked, most);
    };
    window.addEventListener('focus', comeBack);
    return () => window.removeEventListener('focus', comeBack);
  }, [count, ask]);

  const write = useCallback((asked: string) => {
    setAsked(asked);
    setMost(FIRST);
    setNote('');
  }, []);

  /** Changes something, and shows how it is now. */
  const change = async (work: () => Promise<Searched>) => {
    try {
      setSearched(await work());
      setProblem('');
    } catch (error) {
      setProblem(String(error));
    }
  };
  const add = useCallback(
    async (paths: string[]) => {
      if (paths.length === 0) return;
      onOpen();
      setShown(null);
      let came: Added;
      try {
        came = await core.addFolders(paths);
      } catch (error) {
        return setProblem(String(error));
      }
      setSearched(came.searched);
      setProblem('');
      const refused = new Set(came.refused.map(({ path }) => path));
      setNote(added(paths.filter((path) => !refused.has(path)).map(lastPart), came.refused));
    },
    [core, onOpen],
  );

  const isAnswered = asked.trim() !== '' && answer !== null;
  const [word, found] = isAnswered ? [answer.to, answer.found.hits.length] : ['', 0];
  /** For the house. It changes only when there is something else to see. */
  const hunted = useMemo<HuntState>(() => ({ asked: word, files: found }), [word, found]);
  const does = {
    write,
    more: () => setMost((now) => Math.min(MOST, now * 3)),
    /** Asked for from the Ctrl K box. */
    want: (asked: string) => {
      onOpen();
      setPage('search');
      setShown(null);
      if (asked) write(asked);
    },
    /** Shows a place in the panel, without another program. */
    see: ({ path, name }: Hit, spot: Spot) => {
      setNote('');
      setShown({ path, name, spot, asked: answer?.to ?? asked });
    },
    back: () => {
      setNote('');
      setShown(null);
    },
    toFolders: () => {
      count();
      setPage('folders');
    },
    toSearch: () => {
      setPage('search');
      setNote('');
    },
    chooseFolder: async () => {
      const folder = await core.chooseFolder('search');
      if (folder) await add([folder]);
    },
    chooseFiles: async () => add(await core.chooseFiles('find')),
    add,
    remove: (id: number) => change(() => core.removeFolder(id)),
    photos: (id: number, yes: boolean) => change(() => core.readPhotos(id, yes)),
    dayFirst: (yes: boolean) => change(() => core.dayFirst(yes)),
    photosIn: (languages: string[]) => change(() => core.photosAreIn(languages)),
    forget: async () => {
      await change(() => core.forgetEverything());
      setAsked('');
      setAnswer(null);
      setPage('search');
      setNote('Forgotten. Your files are where they were.');
    },
    pause: (yes: boolean) => core.pauseIndex(yes),
    lookAgain: () => core.lookAgain(),
    battery: onBattery,
    open: async (path: string) => {
      const came = await core.openFound(path);
      setNote(
        came === 'folder' ? `Opening ${lastPart(path)} would run it, so you see its folder.` : '',
      );
      if (came === 'gone') setGone((all) => new Set([...all, path]));
    },
  };

  return {
    ...{ core, searched, news, page, shown, asked, gone, note, problem, battery, does },
    /** To the question in the field, or to the one a moment before. */
    answer: isAnswered ? answer.found : null,
    hunted,
    aloud: isAnswered ? heard(answer.to, answer.found) : '',
    tell: setNote,
  };
}

export type Find = ReturnType<typeof useFind>;

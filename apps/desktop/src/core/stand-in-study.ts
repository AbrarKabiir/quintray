import type {
  Card,
  CardWords,
  Checked,
  Deadline,
  Exercise,
  NewCards,
  NewDates,
  StudyDay,
  Topic,
} from './core';

const TODAY = '2026-12-29';

const card = (id: number, front: string, back: string, part: Partial<CardWords> = {}): Card => ({
  id,
  words: { front, back, working: '', tags: [], typed: null, ...part },
  from: null,
});

/** The first three are the ones of the preview. */
const CARDS: Card[] = [
  card(1, 'Which subnet holds 192.168.10.77 /26?', '192.168.10.64 /26', {
    working:
      '26 bits are fixed, so blocks step by 64: 0, 64, 128, 192.\n77 falls between 64 and 127.',
    tags: ['networks'],
    typed: 'text',
  }),
  {
    ...card(
      2,
      'What are the four conditions of a deadlock?',
      'Mutual exclusion, hold and wait, no preemption, circular wait.',
      {
        tags: ['os', 'exam'],
      },
    ),
    from: { name: 'lecture-04.pdf', place: 'page 18' },
  },
  card(3, 'Write −18 in 8 bits', '1110 1110', {
    working: '18 is 0001 0010.\nFlip every bit: 1110 1101. Add 1.',
    tags: ['architecture'],
    typed: 'digits',
  }),
];
const OTHERS: Card[] = [
  card(4, 'Which port has HTTPS?', '443', { tags: ['networks'], typed: 'number' }),
  card(5, 'ডেডলক কী?', 'দুটি প্রসেস একে অপরের জন্য অপেক্ষা করে।', { tags: ['os'] }),
];

const date = (id: number, day: string, title: string, part: Partial<Deadline> = {}): Deadline => ({
  ...{ id, day, title, time: '23:59', note: '', place: '', subject: '' },
  ...{ repeats: false, done: false, over: false },
  ...part,
});
const DATES: Deadline[] = [
  date(1, '2026-12-28', 'Reading for week 14', {
    over: true,
    subject: 'CSE 325 Operating Systems',
  }),
  date(2, TODAY, 'Quiz 5', { subject: 'CSE 340 Computer Architecture' }),
  date(3, '2026-12-31', 'Networks lab 3', {
    subject: 'CSE 321 Computer Networks',
    note: 'Hand in one ZIP with the code and a report of at most four pages.',
    place: 'Portal, Labs',
  }),
  date(4, '2027-01-12', 'Final exam', { time: null, subject: 'CSE 325 Operating Systems' }),
  date(5, '2027-01-18', 'Project meeting', { time: '10:30', repeats: true, done: true }),
];

const EXERCISES: Record<Topic, [question: string, form: string, answer: string, steps: string[]]> =
  {
    numbers: [
      'Write −18 in two’s complement.',
      '8 binary digits',
      '11101110',
      ['18 = 00010010', 'Flip every digit: 11101101', 'Add 1: 11101110'],
    ],
    floats: [
      'Write 0.15625 as a 32-bit float (IEEE 754).',
      '8 hexadecimal digits',
      '3E200000',
      [
        '0.15625 = 1.25 × 2⁻³',
        'Exponent: −3 + 127 = 124 = 01111100',
        'Sign 0, then 01111100, then 01 and 21 zeros',
      ],
    ],
    subnets: [
      'Which subnet holds 192.168.10.77/26?',
      'an address',
      '192.168.10.64/26',
      [
        'A /26 leaves 32 − 26 = 6 bits for hosts, so blocks step by 64.',
        '77 falls between 64 and 127.',
      ],
    ],
    'truth-tables': [
      'Fill in the last column: (A ∧ B) ∨ ¬C',
      '8 digits, from A B C = 000 to 111',
      '10101011',
      ['¬C: 10101010', 'A ∧ B: 00000011', '∨ of both: 10101011'],
    ],
  };

const plain = (text: string) =>
  text
    .toLowerCase()
    .replaceAll(/\s/g, '')
    .replace(/\/\d+$/, '');

/**
 * The attic without a core. `?study=` says how it is: `none` has no cards, `done` is the end of the
 * day, `many` has 90 cards for today, `late` a clock that goes wrong, and `broken` a damaged file.
 */
export function attic(asked: URLSearchParams, calls: [string, ...unknown[]][]) {
  const how = asked.get('study');
  let all = how === 'none' ? [] : [...CARDS, ...OTHERS];
  let queue = how === 'none' || how === 'done' ? [] : all.slice(0, 3).map(({ id }) => id);
  let answered = how === 'done' ? [1, 2, 3] : [];
  let dates = asked.get('dates') === 'none' ? [] : DATES;
  let hidden: Deadline[] = [];
  let gone: Card[] = [];
  let newADay = 20;
  let made = 0;

  const day = (): StudyDay => {
    const next = all.find(({ id }) => id === queue[0]);
    const more = how === 'many' ? 87 : 0;
    return {
      today: TODAY,
      open: queue.length + more,
      new: queue.length > 1 ? 1 : 0,
      later: how === 'done' ? 4 : 0,
      answered: answered.length,
      all: all.length,
      next: all.length > 0 ? '2026-12-31' : null,
      clockIsBehind: how === 'late',
      notice:
        how === 'broken'
          ? 'The file with your cards was damaged. These are the ones of an earlier day. The damaged one is kept: C:\\Users\\Sam\\AppData\\Local\\app.quintray.desktop\\study.db.broken-2026-12-29'
          : null,
      asks: next
        ? { card: next, isNew: next.id === 3, days: [0, 3, 8, next.id === 3 ? 54 : 16] }
        : null,
      aim: { known: 90, newADay },
    };
  };
  const work = <T>(name: string, of: unknown[], change: () => T): T => {
    calls.push([name, ...of]);
    if (asked.has('broken')) throw 'Your cards could not be saved, because the drive is full.';
    return change();
  };
  const byTime = (list: Deadline[]) => list.toSorted((a, b) => a.day.localeCompare(b.day));

  return {
    studyDay: async () => {
      if (how === 'newer') {
        throw 'Your cards were saved by a newer Quintray. Install that version to use them.';
      }
      return day();
    },
    answerCard: async (id: number, grade: number) =>
      work('answerCard', [id, grade], () => {
        queue = queue.filter((one) => one !== id);
        if (grade === 1) queue = [...queue, id];
        else answered = [...answered, id];
        return day();
      }),
    takeBack: async () =>
      work('takeBack', [], () => {
        const last = answered.at(-1);
        if (last !== undefined) queue = [last, ...queue];
        answered = answered.slice(0, -1);
        return day();
      }),
    compare: async (id: number, said: string) =>
      plain(said) === plain(all.find((card) => card.id === id)?.words.back ?? ''),
    answeredToday: async () => all.filter(({ id }) => answered.includes(id)),
    setAim: async (aim: StudyDay['aim']) =>
      work('setAim', [aim], () => {
        newADay = aim.newADay;
        return day();
      }),
    cards: async (question: string, _skip: number, most: number) => {
      const words = question.toLowerCase().split(/\s+/).filter(Boolean);
      const fit = all.filter(({ words: { front, back, tags } }) =>
        words.every((word) => `${front} ${back} ${tags.join(' ')}`.toLowerCase().includes(word)),
      );
      return { cards: fit.toReversed().slice(0, most), count: fit.length, all: all.length };
    },
    addCard: async (words: CardWords, place: unknown) =>
      work('addCard', [words, place], () => {
        const id = 100 + all.length;
        all = [...all, { id, words, from: null }];
        queue = [...queue, id];
        return id;
      }),
    changeCard: async (id: number, words: CardWords) =>
      work('changeCard', [id, words], () => {
        all = all.map((card) => (card.id === id ? { ...card, words } : card));
      }),
    deleteCard: async (id: number) =>
      work('deleteCard', [id], () => {
        gone = all.filter((card) => card.id === id);
        all = all.filter((card) => card.id !== id);
        queue = queue.filter((one) => one !== id);
      }),
    bringBackCard: async (id: number) =>
      work('bringBackCard', [id], () => {
        all = [...all, ...gone];
        gone = [];
      }),
    cardPage: async (id: number) => {
      calls.push(['cardPage', id]);
      const is = (asked.get('page') ?? 'here') as 'here' | 'changed' | 'gone' | 'outside';
      return {
        is,
        path: 'C:\\Users\\Sam\\Documents\\OS\\lecture-04.pdf',
        name: 'lecture-04.pdf',
        spot: { words: 'page 18', key: '"page 18"' },
        asked: 'deadlock',
      };
    },
    importCards: async (path: string): Promise<NewCards> =>
      work('importCards', [path], () => {
        if (path.includes('empty')) {
          throw 'There are no cards in this file. Each line needs a question and an answer.';
        }
        all = [
          ...all,
          card(50, 'What does TCP do that UDP does not?', 'It sends again what was lost.'),
        ];
        return { added: 1, already: 0, notCards: 2, withMedia: 0 };
      }),
    exportCards: async (folder: string) =>
      work('exportCards', [folder], () => `${folder}\\Quintray cards.txt`),
    makeExercise: async (topic: Topic): Promise<Exercise> => {
      made += 1;
      const [question, form] = EXERCISES[topic];
      return { topic, seed: String(made), question, form };
    },
    checkExercise: async (topic: Topic, seed: string, said: string): Promise<Checked> =>
      work('checkExercise', [topic, seed, said], () => {
        const [, , answer, working] = EXERCISES[topic];
        const right = plain(said) === plain(answer);
        return { right, answer, working, kept: right ? null : made < 3 };
      }),
    deadlines: async () => dates,
    importDeadlines: async (path: string): Promise<NewDates> =>
      work('importDeadlines', [path], () => {
        const none = { already: 0, cancelled: 0, over: 0, unclear: 0, unknownZone: 0 };
        const isNew = dates.length === 0;
        dates = DATES;
        return isNew
          ? { ...none, added: 5, changed: 0 }
          : { ...none, added: 0, changed: 1, already: 4 };
      }),
    finishDeadline: async (id: number, yes: boolean) =>
      work('finishDeadline', [id, yes], () => {
        dates = dates.map((one) => (one.id === id ? { ...one, done: yes } : one));
      }),
    leaveOutDeadline: async (id: number, yes: boolean) =>
      work('leaveOutDeadline', [id, yes], () => {
        const all = [...dates, ...hidden];
        hidden = yes ? all.filter((one) => one.id === id) : [];
        dates = byTime(all.filter((one) => !hidden.includes(one)));
      }),
  };
}

import type {
  Added,
  Answer,
  FoundPicture,
  FoundText,
  Hit,
  IndexNews,
  NotSearched,
  Opened,
  Said,
  Searched,
  SearchedFolder,
} from './core';

const HOME = 'C:\\Users\\Sam\\Documents\\';

/** Name, place, sentence. The first six are the ones of the preview. */
const LINES: [string, string, string][] = [
  [
    'OS\\lecture-04.pdf',
    'page 18',
    'Deadlock needs four conditions: mutual exclusion, hold and wait, no preemption, circular wait.',
  ],
  [
    'OS\\os-week-5.pptx',
    'slide 9',
    'The banker’s algorithm avoids deadlock by checking for a safe state.',
  ],
  ['OS\\Philosophers.java', 'line 42', '// always pick the lower fork first, so no circular wait'],
  ['study-group.txt', '12 March 2026', 'Sami: is paging in the midterm or only deadlock?'],
  [
    'Networks\\networks-lab-3.docx',
    'below “Subnets of one network”',
    'Split 192.168.10.0/24 into four equal subnets.',
  ],
  ['Photos\\whiteboard.jpg', '', 'B+ tree: all records in the leaves, leaves linked'],
  ['OS\\lecture-04.pdf', 'page 21', 'To recover from a deadlock, end one process after the other.'],
  ['OS\\lecture-04.pdf', 'page 3', 'Today: deadlock, and what a circular wait is.'],
  ['OS\\ডেডলক.md', 'line 3', 'ডেডলক মানে দুটি প্রসেস একে অপরের জন্য অপেক্ষা করে (deadlock).'],
];

const folder = (id: number, path: string, part: Partial<SearchedFolder> = {}): SearchedFolder => ({
  ...{ id, path, photos: false, files: 0, leftOut: 0, unread: 0, there: true },
  ...part,
});

const OUT: NotSearched[] = [
  { path: `${HOME}OS\\old\\marks-2024.pdf`, why: 'It needs a password.' },
  { path: `${HOME}OS\\recording.zip`, why: 'Quintray does not search in this kind of file.' },
  { path: `${HOME}OS\\notes.doc`, why: 'It is in the format from before 2007.' },
];

/** The library without a core. `asked` are the words of the address, see `stand-in.ts`. */
export function library(asked: URLSearchParams, calls: [string, ...unknown[]][]) {
  const all = [
    folder(1, `${HOME}OS`, { files: 812, leftOut: 3, unread: 38 }),
    folder(2, `${HOME}Networks`, { files: 391, photos: true }),
    folder(3, 'E:\\Backup of the old laptop', { files: 64, there: false }),
    folder(4, `${HOME}study-group.txt`, { files: 1 }),
  ];
  const which = asked.get('folders');
  let searched: Searched = {
    folders: which === 'none' ? [] : which === 'one' ? all.slice(0, 1) : all,
    dayFirst: null,
    dayOrMonth: which === 'one' ? 0 : 1,
    languages: ['eng'],
  };
  const change = (name: string, of: unknown[], part: Partial<Searched>) => {
    calls.push([name, ...of]);
    if (asked.has('broken')) throw 'The list of folders could not be saved: the drive is full.';
    searched = { ...searched, ...part };
    return searched;
  };
  const eachFolder = (id: number, part: Partial<SearchedFolder>) =>
    searched.folders.map((one) => (one.id === id ? { ...one, ...part } : one));
  const listeners = new Set<(news: IndexNews) => void>();

  const core = {
    searched: async () => searched,
    addFolders: async (paths: string[]): Promise<Added> => {
      const isThere = (path: string) => searched.folders.some((one) => one.path === path);
      const refused = paths
        .filter(isThere)
        .map((path) => ({ path, why: 'This one is searched already.' }));
      const fresh = paths
        .filter((path) => !isThere(path))
        .map((path, i) => folder(10 + searched.folders.length + i, path));
      change('addFolders', [paths], { folders: [...searched.folders, ...fresh] });
      return { searched, refused };
    },
    removeFolder: async (id: number) =>
      change('removeFolder', [id], { folders: searched.folders.filter((one) => one.id !== id) }),
    readPhotos: async (id: number, yes: boolean) =>
      change('readPhotos', [id, yes], { folders: eachFolder(id, { photos: yes }) }),
    dayFirst: async (yes: boolean) => change('dayFirst', [yes], { dayFirst: yes }),
    photosAreIn: async (languages: string[]) => change('photosAreIn', [languages], { languages }),
    forgetEverything: async () =>
      change('forgetEverything', [], { folders: [], dayFirst: null, dayOrMonth: 0 }),
    notSearched: async () => OUT,
    search: async (question: string, most: number) => {
      calls.push(['search', question, most]);
      if (asked.has('no-index')) throw 'The index could not be read.';
      return found(question, most);
    },
    seeFound: async (path: string, spot: string, question: string): Promise<FoundText | null> => {
      calls.push(['seeFound', path, spot]);
      if (path.endsWith('.txt')) return null;
      return around(path, spot, question);
    },
    pictureOfFound: async (path: string): Promise<FoundPicture | null> => {
      if (path.endsWith('.jpg')) return { src: drawnBoard(), marks: [] };
      if (!path.endsWith('.pdf')) return null;
      return {
        src: drawnLecture(),
        marks: [
          [0.13, 0.54, 0.147, 0.024],
          [0.296, 0.786, 0.145, 0.024],
        ],
      };
    },
    openFound: async (path: string): Promise<Opened> => {
      calls.push(['openFound', path]);
      if (path.endsWith('.txt')) return 'gone';
      return path.endsWith('.java') ? 'folder' : 'file';
    },
    pauseIndex: (yes: boolean) => {
      calls.push(['pauseIndex', yes]);
      if (yes) tell({ is: 'waiting', why: 'paused' });
    },
    lookAgain: () => void calls.push(['lookAgain']),
    onIndex: (listener: (news: IndexNews) => void) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
  const tell = (news: IndexNews) => {
    for (const listener of listeners) listener(news);
  };
  return { core, tell };
}

const CODE = `    while (true) {
      think();
      // always pick the lower fork first, so no circular wait
      Fork first = left.id < right.id ? left : right;
      Fork second = first == left ? right : left;
      synchronized (first) {
        synchronized (second) {
          eat();
        }
      }
    }`;

function around(path: string, spot: string, question: string): FoundText {
  const isIt = ([name, place]: [string, string, string]) =>
    path.endsWith(name) && JSON.stringify(place) === spot;
  const line = LINES.find(isIt)?.[2] ?? '';
  const isCode = path.endsWith('.java');
  const parts = marked(isCode ? CODE : line, plain(question).split(/\s+/).filter(Boolean));
  const first = parts.findIndex(({ marked }) => marked);
  return { parts, first: first < 0 ? null : first, startsLater: isCode, goesOn: isCode };
}

const drawing = (size: string, inside: string) =>
  `data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 ${size}' font-family='sans-serif' fill='#1c2334'>${inside}</svg>`,
  )}`;

/** Page 18 of a lecture, as a PDF from slides looks. */
const drawnLecture = () =>
  drawing(
    `595 842' width='910' height='1288`,
    `<rect width='595' height='842' fill='#fff'/>
     <text x='78' y='120' font-size='30' font-weight='700'>When nobody can go on</text>
     ${[
       'Each process holds something that another',
       'one needs, and all of them wait.',
       '',
       'The state of a system is a graph: an arrow',
       'goes from each process to what it waits for.',
       'A circle in it means that nobody moves.',
       '',
       '',
       'Deadlock needs four conditions: mutual',
       'exclusion, hold and wait, no preemption,',
       'circular wait.',
       '',
       'Take one of them away, and it cannot',
       'happen any more. How to prevent',
       'or avoid a deadlock comes next.',
     ]
       .map((line, i) => `<text x='78' y='${200 + i * 34.4}' font-size='21'>${line}</text>`)
       .join('')}`,
  );

const drawnBoard = () =>
  drawing(
    `800 500' width='800' height='500`,
    `<rect width='800' height='500' fill='#dfe4e2'/>
     <rect x='14' y='14' width='772' height='472' rx='6' fill='#f7faf8'/>
     <g font-size='34' fill='#2a4d9b'><text x='60' y='90'>B+ tree:</text>
     <text x='60' y='140'>all records in the leaves, leaves linked</text></g>
     <g fill='none' stroke='#b23b32' stroke-width='4'><rect x='330' y='210' width='140' height='54'/>
     <path d='M350 264 L180 350 M400 264 V350 M450 264 L620 350'/>
     <rect x='110' y='350' width='140' height='54'/><rect x='330' y='350' width='140' height='54'/>
     <rect x='550' y='350' width='140' height='54'/><path d='M250 377 H330 M470 377 H550'/></g>`,
  );

const plain = (text: string) => text.toLowerCase();

/** Every word somewhere in the line, as the core does it. */
function found(question: string, most: number): Answer {
  const words = plain(question).split(/\s+/).filter(Boolean);
  const lines = LINES.filter(([name, , line]) =>
    words.every((word) => plain(`${name} ${line}`).includes(word)),
  );
  const hits = [...Map.groupBy(lines, ([path]) => path)].map(
    ([path, places]): Hit => ({
      path: HOME + path,
      name: path.split('\\').pop() ?? path,
      places: places.map(([, spot, line]) => ({
        spot: { words: spot, key: JSON.stringify(spot) },
        said: marked(line, words),
      })),
    }),
  );
  if (question === 'many') {
    return {
      ...{ more: true, instead: null, alone: [] },
      hits: Array.from({ length: most }, (_, i) => ({
        path: `${HOME}many\\chapter-${i + 1}.pdf`,
        name: `chapter-${i + 1}.pdf`,
        places: [
          {
            spot: { words: `page ${i + 2}`, key: String(i) },
            said: marked('One of many pages.', ['many']),
          },
        ],
      })),
    };
  }
  const alone = words
    .map((word) => ({
      word,
      files: LINES.filter(([, , line]) => plain(line).includes(word)).length,
    }))
    .filter(({ files }) => files > 0);
  return {
    hits: hits.slice(0, most),
    more: hits.length > most,
    instead: question === 'dedlock' ? 'deadlock' : null,
    alone: hits.length === 0 && words.length > 1 && alone.length === words.length ? alone : [],
  };
}

function marked(line: string, words: string[]): Said[] {
  const pattern = words.map((word) => word.replaceAll(/[^\p{L}\p{M}\p{N}]/gu, '\\$&')).join('|');
  return line
    .split(new RegExp(`(${pattern})`, 'giu'))
    .filter(Boolean)
    .map((text) => ({ text, marked: words.includes(plain(text)) }));
}

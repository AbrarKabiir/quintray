import type { JobState, Limit, PaperWish } from './core';

/** What the office would give back, for the stand-in. */
export function pretended({ paths, work }: PaperWish): JobState {
  const [first = ''] = paths;
  const stem = first.replace(/\.[^.]+$/, '');
  const done = (path: string, proof: string, notes: string[] = []) =>
    ({ is: 'done', path, proof, notes }) as const;
  switch (work.does) {
    case 'to-word':
      return {
        ...done(`${stem}.docx`, '12 pages in the PDF, 12 in Word. 3,921 of 4,002 words kept.', [
          'Words are missing or changed on page 6.',
          'It looks different on page 9.',
          'Word had to guess what is a paragraph and what is a table. Read it once.',
        ]),
        report: REPORT,
      };
    case 'read':
      return {
        ...done(
          `${stem}${work.pdf ? ' with text.pdf' : '.txt'}`,
          '2 pages read. 2 of 52 words are unclear.',
          work.pdf ? [] : ['Unclear words have a (?) behind them in the file.'],
        ),
        reading: READING,
      };
    case 'join':
      return done(`${stem} and ${paths.length - 1} more.pdf`, '41 pages, each like its original.');
    case 'album':
      return done(`${stem}.pdf`, 'Every photo is on its page, in this order.');
    case 'arrange':
      return done(`${stem} edited.pdf`, `${work.leaves.length} pages, each like its original.`);
    case 'split-at':
    case 'split-every':
      return done(`${stem} in parts`, '12 PDFs. Every page is like its original.');
    case 'shrink':
      return done(`${stem} small.pdf`, '2.4 MB became 1.1 MB. Every page looks the same.');
    case 'pictures':
      return done(
        `${stem} as pictures`,
        '12 pictures compared with the PDF. The largest is 1240 × 1754.',
      );
    case 'fit': {
      const { limit } = work;
      const bytes = limit?.bytes ? Math.round(limit.bytes * 0.98) : 3_100_000;
      return {
        ...done(
          `${stem} ${limit ? 'small' : 'without place'}.${first.split('.').pop()}`,
          `${bytes / 1e6} MB instead of 48.2 MB. Every page compared with the original.`,
          limit ? ['Photos have 150 dots per inch now.'] : [],
        ),
        bytes,
      };
    }
    case 'pack':
      return {
        ...done(
          `${first.slice(0, first.lastIndexOf('\\'))}\\${work.name}.zip`,
          'Checked. 14 files, 2.1 MB. Unpacked once, and every file is the same as yours.',
          ['4 things were left out.'],
        ),
        bytes: 2_100_000,
      };
    case 'to-pdf':
      return done(`${stem}.pdf`, '2 pages, as many as in Office. 412 of 412 words found in it.');
  }
}

const limit = (name: string, bytes: number | null, width: number | null = null): Limit => ({
  ...{ name, bytes, width },
});
/** The same as in `crates/core/src/limits.rs`. */
export const LIMITS = [
  limit('University portal', 10_000_000),
  limit('WhatsApp', 64_000_000),
  limit('Instagram', null, 1080),
  limit('Facebook', null, 2048),
  limit('Teams', 100_000_000),
  limit('Email', 20_000_000),
];

const REPORT = {
  pages: [12, 12] as [number, number],
  words: [4002, 3921] as [number, number],
  pictures: [7, 7] as [number, number],
  tables: 3,
  lookAt: [
    {
      page: 6,
      missing: 81,
      words: ['throughput', '17', 'ms', 'turnaround', 'preemptive', 'quantum', '4.2'],
    },
    { page: 9, missing: 0, words: [] },
  ],
};

const line = (starts: boolean, ...pieces: string[]) => ({ starts, pieces });
const READING = [
  {
    lines: [
      line(true, 'Q3. Explain why a B+ tree keeps its leaves linked.'),
      line(true, 'A range query can walk the leaves in ', 'ordcr ', 'without'),
      line(false, 'going back up the tree.'),
    ],
  },
  {
    lines: [
      line(true, 'Q4. How many leaves does a tree of height 2 have, when'),
      line(false, 'each node holds ', 'l00 ', 'keys?'),
      line(true, 'Between 2 and 101. Every inner node has one more child than keys.'),
    ],
  },
];

/** A page with a heading, some lines and a picture on every third one. Always the same. */
export function drawnPage(path: string, page: number): string {
  const tint = path.includes('scan') ? '#e9e4d6' : '#fff';
  const lines = Array.from({ length: 13 }, (_, i) => {
    const long = 60 + ((page * 31 + i * 17) % 23) - (i % 5 === 4 ? 34 : 0);
    return `<rect x='14' y='${38 + i * 7}' width='${long}' height='2.4' fill='#8f8c86'/>`;
  });
  const picture =
    page % 3 === 2
      ? "<rect x='14' y='36' width='82' height='40' fill='#a9cdf5'/><circle cx='74' cy='50' r='7' fill='#ffd48a'/>"
      : '';
  const drawing =
    `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 110 142' width='220' height='284'>` +
    `<rect width='110' height='142' fill='${tint}'/>` +
    `<text x='14' y='26' font-family='sans-serif' font-size='11' font-weight='700' fill='#1c2334'>Part ${page + 1}</text>` +
    `${lines.join('')}${picture}</svg>`;
  return `data:image/svg+xml,${encodeURIComponent(drawing)}`;
}

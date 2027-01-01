import type { Format, Kind } from '../core/core';
import { ALL, facts, nameOf } from '../core/formats';
import type { Wanted } from '../papers/papers';
import type { Season, Tool } from '../scene/seasons';
import type { SendWish } from '../share/share';
import type { StudyPage } from '../study/useStudy';
import { TOOL_NAMES } from '../words';

export type Does =
  | { is: 'open'; tool: Tool }
  /** Files of this kind should become that. */
  | { is: 'convert'; kind: Kind; to: Format }
  /** Papers that are there, or that are brought now, are for this. */
  | { is: 'papers'; wanted: Wanted }
  /** What is there, or brought now, should be sent. */
  | { is: 'share'; wanted: SendWish }
  /** Words to look for in the library. */
  | { is: 'find'; asked: string }
  /** A page of the attic, or an empty card. */
  | { is: 'study'; wanted: StudyPage | 'new-card' }
  | { is: 'season'; season: Season }
  | { is: 'sound'; on: boolean }
  | { is: 'aside'; aside: 'history' | 'settings' | 'limits' };

export interface Command {
  name: string;
  /** Small, on the right: where it happens, or when it comes. */
  side: string;
  /** More words to find it by. */
  also?: string;
  /** From what to what, for who types "pdf to word". */
  turns?: [string, string];
  does: Does;
}

/** Other words people use for the same type. */
const ALSO: Partial<Record<Format, string>> = {
  jpg: 'jpeg',
  tiff: 'tif',
  heic: 'heif iphone',
  m4a: 'aac',
  ogg: 'opus vorbis',
};
const KIND_WORDS: Record<Kind, string> = {
  picture: 'photos pictures images',
  video: 'videos films movies',
  sound: 'sounds audio music',
};

const canBecome = (kind: Kind, to: Format): Format[] =>
  ALL.filter((from) => facts(from).kind === kind && facts(from).targets.includes(to));

function conversion(kind: Kind, to: Format): Command {
  const becomes = facts(to).kind;
  const name =
    kind === 'video' && becomes === 'sound'
      ? `Take the sound out of a video${to === 'mp3' ? '' : `, as ${nameOf(to)}`}`
      : kind === 'video' && becomes === 'picture'
        ? `Make a ${nameOf(to)} from a video`
        : `Convert ${{ picture: 'photos', video: 'videos', sound: 'sound' }[kind]} to ${nameOf(to)}`;
  return { name, side: TOOL_NAMES.convert, does: { is: 'convert', kind, to } };
}

const LIKELY = [
  conversion('picture', 'jpg'),
  conversion('video', 'mp4'),
  conversion('video', 'mp3'),
];
const OTHERS = (['picture', 'video', 'sound'] as const)
  .flatMap((kind) =>
    ALL.filter((to) => canBecome(kind, to).length > 0).map((to) => conversion(kind, to)),
  )
  .filter(({ name }) => !LIKELY.some((likely) => likely.name === name));

const paper = (wanted: Wanted, name: string, also: string, turns?: [string, string]): Command => ({
  name,
  side: TOOL_NAMES.documents,
  also,
  ...(turns && { turns }),
  does: { is: 'papers', wanted },
});

const PAPERS = [
  paper('to-word', 'Turn a PDF into Word', 'docx edit convert', ['pdf', 'word docx']),
  paper('join', 'Join PDFs', 'merge combine together'),
  paper('pages', 'Move, turn or leave out pages of a PDF', 'order rotate delete remove edit'),
  paper('split', 'Split a PDF', 'cut separate extract'),
  paper('shrink', 'Make a PDF smaller', 'shrink compress size'),
  paper('pictures', 'Turn PDF pages into pictures', 'images', [
    'pdf',
    'jpg jpeg png pictures images photos',
  ]),
  paper('album', 'Make a PDF from photos', 'pictures images', [
    'jpg jpeg png heic photos pictures images',
    'pdf',
  ]),
  paper('to-pdf', 'Make a PDF from Word, PowerPoint or Excel', 'docx pptx xlsx office', [
    'word docx powerpoint pptx excel xlsx office',
    'pdf',
  ]),
  paper('read', 'Read the text of a scan', 'ocr words recognise photo copy', [
    'scan photo picture image pdf',
    'text txt',
  ]),
];

const send = (wanted: SendWish, name: string, also: string): Command => ({
  ...{ name, side: TOOL_NAMES.share, also },
  does: { is: 'share', wanted },
});

const SHARE = [
  send('fit', 'Make a file fit a limit', 'smaller size mb portal email whatsapp teams send small'),
  send('pack', 'Pack an assignment', 'zip homework lab submit hand in folder'),
  send(
    'clean',
    'Take the place out of photos and videos',
    'location gps camera time date metadata exif private remove send',
  ),
];

const FIND: Command[] = [
  {
    ...{ name: 'Search your files', side: TOOL_NAMES.find },
    also: 'find look lectures notes code chats slides words where',
    does: { is: 'find', asked: '' },
  },
];

/** "find deadlock" looks for the word in the person's files. */
export function searchFor(typed: string): Command | null {
  const asked = /^\s*(?:find|search|look for)\s+(.*\S)/i.exec(typed)?.[1];
  if (!asked) return null;
  const short = asked.length > 30 ? `${asked.slice(0, 30).trimEnd()}…` : asked;
  return {
    ...{ name: `Find “${short}” in your files`, side: TOOL_NAMES.find },
    does: { is: 'find', asked },
  };
}

const study = (wanted: StudyPage | 'new-card', name: string, also: string): Command => ({
  ...{ name, side: TOOL_NAMES.study, also },
  does: { is: 'study', wanted },
});

const STUDY = [
  study('today', 'Answer today’s cards', 'study learn flashcards repeat remember anki questions'),
  study('new-card', 'Make a card', 'new add write flashcard question'),
  study('cards', 'Look through your cards', 'all flashcards anki import export change delete'),
  study(
    'practise',
    'Practise subnets, binary and truth tables',
    'practice exercise ieee 754 float two complement hexadecimal networks logic',
  ),
  study('deadlines', 'See your deadlines', 'calendar ics due homework exam dates import portal'),
];

/** Everything the app can be asked for, the most likely first. */
export function commands(season: Season, sound: boolean): Command[] {
  const other = season === 'winter' ? 'summer' : 'winter';
  return [
    ...LIKELY,
    ...PAPERS.slice(0, 2),
    {
      name: 'See past jobs',
      side: 'History',
      does: { is: 'aside', aside: 'history' },
    },
    {
      name: 'Open the settings',
      side: 'Settings',
      also: 'choose save folder engines licences version volume',
      does: { is: 'aside', aside: 'settings' },
    },
    { name: `Switch to ${other}`, side: '', does: { is: 'season', season: other } },
    {
      name: `Turn the sound ${sound ? 'off' : 'on'}`,
      side: '',
      also: 'wind notes volume mute quiet',
      does: { is: 'sound', on: !sound },
    },
    ...FIND,
    ...STUDY.slice(0, 2),
    ...SHARE,
    {
      name: 'Change the limits and names of assignments',
      side: 'Settings',
      also: 'rules places edit pattern',
      does: { is: 'aside', aside: 'limits' },
    },
    ...PAPERS.slice(2),
    ...OTHERS,
    ...STUDY.slice(2),
  ];
}

const words = (text: string) => text.toLowerCase().split(/\s+/).filter(Boolean);
const wordsOf = (format: Format) => `${nameOf(format)} ${ALSO[format] ?? ''}`;

/** Every word must be the start of a word in the text. */
function has(text: string, typed: string[]): boolean {
  const known = words(text.replace(/[,.]/g, ' '));
  return typed.every((word) => known.some((k) => k.startsWith(word)));
}

/** "mkv to mp4" says from what and to what. Anything else is looked for in the names. */
export function search(all: readonly Command[], typed: string): Command[] {
  const inFiles = searchFor(typed);
  if (inFiles) return [inFiles];
  const [before = '', after] = ` ${typed} `.toLowerCase().split(/\sto\s/);
  // Short words are left out here: they are the beginning of "to", or "a" and "of".
  const given = words(before).filter((word) => word.length > 2);
  return all.filter(({ name, side, also = '', turns, does }) => {
    if (turns && after !== undefined)
      return has(`convert make turn ${turns[0]}`, given) && has(turns[1], words(after));
    if (does.is !== 'convert') return has(`${name} ${side} ${also}`, words(typed));
    const from = `${KIND_WORDS[does.kind]} ${canBecome(does.kind, does.to).map(wordsOf).join(' ')}`;
    const to = `${wordsOf(does.to)} ${facts(does.to).kind === 'sound' ? KIND_WORDS.sound : ''}`;
    return after === undefined
      ? has(`${name} ${from} ${to}`, words(typed).length > 1 ? given : words(typed))
      : has(`convert ${from}`, given) && has(to, words(after));
  });
}

import type { Format, Kind } from '../core/core';
import { ALL, facts, nameOf } from '../core/formats';
import type { Season, Tool } from '../scene/seasons';
import { COMING, TOOL_NAMES } from '../words';

export type Does =
  | { is: 'open'; tool: Tool }
  /** Files of this kind should become that. */
  | { is: 'convert'; kind: Kind; to: Format }
  | { is: 'season'; season: Season }
  | { is: 'sound'; on: boolean }
  | { is: 'aside'; aside: 'history' | 'settings' };

export interface Command {
  name: string;
  /** Small, on the right: where it happens, or when it comes. */
  side: string;
  /** More words to find it by. */
  also?: string;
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

const LATER = (Object.keys(COMING) as (keyof typeof COMING)[]).flatMap((tool) =>
  COMING[tool].plans.map((plan): Command => {
    const name = plan.charAt(0).toUpperCase() + plan.slice(1);
    return { name, side: `Comes in ${COMING[tool].version}`, does: { is: 'open', tool } };
  }),
);

/** Everything the app can be asked for, the most likely first. */
export function commands(season: Season, sound: boolean): Command[] {
  const other = season === 'winter' ? 'summer' : 'winter';
  return [
    ...LIKELY,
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
    ...OTHERS,
    ...LATER,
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
  const [before = '', after] = ` ${typed} `.toLowerCase().split(/\sto\s/);
  return all.filter(({ name, side, also = '', does }) => {
    if (does.is !== 'convert') return has(`${name} ${side} ${also}`, words(typed));
    const from = `${KIND_WORDS[does.kind]} ${canBecome(does.kind, does.to).map(wordsOf).join(' ')}`;
    const to = `${wordsOf(does.to)} ${facts(does.to).kind === 'sound' ? KIND_WORDS.sound : ''}`;
    // Short words are left out here: they are the beginning of "to", or "a" and "of".
    const given = words(before).filter((word) => word.length > 2);
    return after === undefined
      ? has(`${name} ${from} ${to}`, words(typed).length > 1 ? given : words(typed))
      : has(`convert ${from}`, given) && has(to, words(after));
  });
}

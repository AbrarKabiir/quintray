/** One valley, two seasons, five lights. A season is only data, so a third one has to fit this shape. */

export const TOOLS = ['convert', 'documents', 'share', 'find', 'study'] as const;
export type Tool = (typeof TOOLS)[number];

export const SEASONS = ['winter', 'summer'] as const;
export type Season = (typeof SEASONS)[number];

export type Air = 'snow' | 'seeds' | 'fireflies';

export interface Look {
  /** Sky colours from top to horizon. They tint the light, the sky itself is a picture. */
  sky: readonly [string, string, string, string];
  /** The ground in light and in shade. */
  ground: readonly [string, string];
  /** The colour of the sun or the moon. */
  key: string;
  /**
   * A shade behind the tool name, where the sky is too much like the word. Red, green, blue in the
   * colour of that light, then how strong it is.
   */
  shade?: string;
  /** Moonlit scenes are darker and have white text in both seasons. */
  night?: true;
}

const LOOKS: Record<Season, Record<Tool, Look>> = {
  winter: {
    convert: {
      sky: ['#101a38', '#2f3d6b', '#a85f62', '#ffb079'],
      ground: ['#8d8fb6', '#2a3356'],
      key: '#ffb48a',
      shade: '58 22 30 / 0.4',
    },
    documents: {
      sky: ['#1f3b5b', '#4f7390', '#c9a578', '#ffdf9f'],
      ground: ['#a4aebf', '#34455f'],
      key: '#ffdca6',
      shade: '58 38 14 / 0.6',
    },
    share: {
      sky: ['#040d1a', '#08202f', '#0f434c', '#2a7a74'],
      ground: ['#6d98a6', '#15303c'],
      key: '#a5f5df',
      shade: '4 13 26 / 0.4',
    },
    find: {
      sky: ['#060e24', '#112750', '#2f5288', '#7fa3d2'],
      ground: ['#86a2cc', '#1d325b'],
      key: '#cfe2ff',
      shade: '6 14 36 / 0.4',
      night: true,
    },
    study: {
      sky: ['#26365f', '#5f6794', '#d68e98', '#ffd0ba'],
      ground: ['#aca4c0', '#3e456b'],
      key: '#ffcbbd',
      shade: '58 22 46 / 0.65',
    },
  },
  summer: {
    convert: {
      sky: ['#7db4e0', '#aad3e6', '#ffe0a6', '#ffc873'],
      ground: ['#a7b757', '#4d6c34'],
      key: '#ffd79a',
      shade: '255 226 170 / 0.4',
    },
    documents: {
      sky: ['#8cc3e8', '#bfe0ee', '#fff3d0', '#ffe9ac'],
      ground: ['#b4c765', '#5a7f3e'],
      key: '#fff0cc',
    },
    share: {
      sky: ['#5fbcd6', '#93d8dc', '#cdf0e4', '#ecfbee'],
      ground: ['#8ac873', '#38784a'],
      key: '#fffbe6',
      shade: '222 246 236 / 0.4',
    },
    find: {
      sky: ['#0c1a42', '#21407e', '#5a78b8', '#b4b0d8'],
      ground: ['#5b867a', '#1c3b48'],
      key: '#cfe0ff',
      shade: '7 13 30 / 0.35',
      night: true,
    },
    study: {
      sky: ['#9cb4e6', '#d3c0e2', '#ffcdc8', '#ffe4c6'],
      ground: ['#b2ba74', '#587650'],
      key: '#ffdccb',
      shade: '255 214 208 / 0.4',
    },
  },
};

export const lookOf = (tool: Tool, season: Season): Look => LOOKS[season][tool];

/** The sky and the still picture of the house have the same name in their two folders. */
export const pictureName = (tool: Tool, season: Season): string => `${season}-${tool}.webp`;

/** Dark text is only readable on a summer day. */
export const isBright = (tool: Tool, season: Season): boolean =>
  season === 'summer' && !lookOf(tool, season).night;

export function airOf(tool: Tool, season: Season): Air {
  if (season === 'winter') return 'snow';
  return lookOf(tool, season).night ? 'fireflies' : 'seeds';
}

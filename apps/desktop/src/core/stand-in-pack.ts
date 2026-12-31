import type { LeftOut, Named, PackSeen, PackWords } from './core';

const out = (path: string, why: string, files = 1, bytes = 120, mayReturn = true): LeftOut => ({
  ...{ path, files, bytes, why, mayReturn },
});
const LEFT_OUT = [
  out('.env', 'A file with this name holds passwords.'),
  out('.git', 'A program makes this again by itself.', 214, 1_900_000),
  out('bin', 'A program makes this again by itself.', 31, 48_000_000),
  out('data', 'This only points to another place.', 1, 0, false),
  out('src\\cloud.ts', "There is a key for Amazon's cloud in it.", 1, 2_100),
];
const FILES = ['README.md', 'report.pdf', 'src\\main.ts', 'src\\schedule.ts', 'src\\queue.ts'];

/** What the core would find in a folder. The names say what is special about it. */
export function packSeen(root: string, putBack: readonly string[]): PackSeen {
  const name = root.split('\\').pop() ?? '';
  if (name.startsWith('gone'))
    return { is: 'refused', reason: 'This folder is not there any more.' };
  if (name.startsWith('empty')) return { is: 'seen', count: 0, bytes: 0, files: [], leftOut: [] };
  const back = LEFT_OUT.filter(({ path }) => putBack.includes(path));
  const sum = (of: 'files' | 'bytes') => back.reduce((all, one) => all + one[of], 0);
  const files = [...FILES, ...back.map(({ path }) => path)].toSorted();
  return {
    is: 'seen',
    count: 14 + sum('files'),
    bytes: 3_400_000 + sum('bytes'),
    files,
    leftOut: name.startsWith('tidy') ? [] : LEFT_OUT.filter((one) => !back.includes(one)),
  };
}

export function named(pattern: string, words: PackWords): Named {
  const wrong = (problem: string): Named => ({ name: null, problem });
  if (!pattern.trim()) return wrong('The name is empty.');
  if (/\{[^}]*$/.test(pattern)) return wrong('In the pattern, a { is never closed.');
  const strange = /\{(?!(?:id|course|task|name|date)\})(.*?)\}/.exec(pattern)?.[1];
  if (strange !== undefined)
    return wrong(`The pattern has {${strange}} in it, and Quintray does not know what that is.`);
  let missing = '';
  const name = pattern.replaceAll(/\{(\w+)\}/g, (_, word: string) => {
    const text = words[word as keyof PackWords].trim();
    if (!text) missing ||= word;
    return text;
  });
  return missing
    ? { name: null, problem: `The name still needs your ${missing}.` }
    : { name, problem: null };
}

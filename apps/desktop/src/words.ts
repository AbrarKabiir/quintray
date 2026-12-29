/** Sentences the app says in more than one place. The tone is set in docs/DESIGN.md under "Words". */

export function howManyReady(ready: number, all: number): string {
  if (all === 1) return ready === 1 ? 'Your file is ready' : 'Your file is not ready';
  if (ready === all) return `All ${all} files are ready`;
  if (ready === 0) return `None of the ${all} are ready`;
  return `${ready} of ${all} ${ready === 1 ? 'is' : 'are'} ready`;
}

export const TOOL_NAMES = {
  convert: 'Convert',
  documents: 'Documents',
  share: 'Share',
  find: 'Find',
  study: 'Study',
} as const;

import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

// Paths are relative to apps/desktop, where the tests run.
const design = readFileSync('../../docs/DESIGN.md', 'utf8');
const pictures = readdirSync('tests/screens/pictures');

/** Which picture shows which state of docs/DESIGN.md. */
const SHOWN: Record<string, Record<string, string>> = {
  Convert: {
    'Nothing yet': 'shell-convert',
    'files ready': 'convert-ready',
    converting: 'convert-converting',
    checking: 'convert-checking',
    'some failed with a next step': 'convert-some-failed',
    'all ready': 'convert-all-ready',
  },
  'Documents: To Word': {
    'Pick a file': 'papers-one-pdf',
    working: 'papers-word-at-work',
    'report of what was kept': 'to-word-report',
    'pages to check': 'to-word-check',
  },
  'Documents: Join': {
    'Order the files': 'papers-order',
    'joined and checked': 'papers-joined',
  },
  'Documents: Read a scan': {
    'Pick a scan': 'papers-pick-a-scan',
    'text with unclear words marked': 'scan-text',
    copied: 'scan-copied',
  },
  Share: {
    'Choose a limit': 'share-limit',
    shrinking: 'share-shrinking',
    'ready to send': 'share-ready',
    'cannot get that small': 'share-cannot',
  },
  Find: {
    'Pick folders': 'find-first',
    'indexing with a count': 'find-reading',
    results: 'find-results',
    'nothing found with a suggestion': 'find-nothing',
  },
  Study: {
    Question: 'study-question',
    'answer with working': 'study-answer',
    'done for today': 'study-done',
    'no cards yet': 'study-none',
  },
  'Study: Cards': { 'All cards': 'cards-all', 'one card on paper': 'cards-form' },
  'Study: Practise': {
    Question: 'practise-question',
    right: 'practise-right',
    'wrong with the steps': 'practise-wrong',
  },
  'Study: Deadlines': { 'None yet': 'deadlines-none', 'what is due': 'deadlines-list' },
  'Do something (Ctrl K)': {
    Suggestions: 'palette-suggestions',
    filtered: 'palette-filtered',
    'nothing matches': 'palette-nothing',
  },
  'First run': {
    'One sentence, which engines were found, "Bring something in". No tour': 'first-run',
  },
  Settings: {
    'Save location, sound volume, season': 'settings',
    'app limits, assignment name pattern': 'limits',
    'engines and licences': 'settings-end',
  },
  History: { 'Past jobs with result and "Open folder"': 'history-full', empty: 'history-empty' },
  'Missing engine': {
    'What it is needed for, how to get it, what still works without it': 'engine',
  },
};

const table = design
  .split('## Every screen')[1]
  ?.split('\n## ')[0]
  ?.split('\n')
  .filter((line) => line.startsWith('|'))
  .slice(2)
  .map((line) =>
    line
      .replaceAll('*new*', '')
      .split('|')
      .map((cell) => cell.trim().replaceAll(/\s+(?=,|$)/g, '')),
  )
  .map(([, screen = '', states = '']) => ({ screen, states }));

describe('every state in docs/DESIGN.md', () => {
  it('belongs to a screen that is shown here', () => {
    expect(table?.length).toBeGreaterThan(10);
    const known = Object.keys(SHOWN).toSorted();
    expect(table?.map(({ screen }) => screen).toSorted()).toEqual(known);
  });

  for (const [screen, states] of Object.entries(SHOWN)) {
    it(`has pictures: ${screen}`, () => {
      const wanted = table?.find((row) => row.screen === screen)?.states;
      expect(Object.keys(states).join(', ')).toBe(wanted);
      for (const name of Object.values(states)) {
        for (const season of ['winter', 'summer']) {
          expect(pictures).toContain(`${name}-${season}.jpg`);
        }
      }
    });
  }
});

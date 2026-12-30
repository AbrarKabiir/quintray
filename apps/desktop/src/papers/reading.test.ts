import { describe, expect, it } from 'vitest';
import { asText, hasUnclear, paragraphs } from './reading';

const line = (starts: boolean, ...pieces: string[]) => ({ starts, pieces });
const page = {
  lines: [
    line(true, 'A range query can walk the leaves in ', 'ordcr ', 'without'),
    line(false, 'going back up.'),
    line(true, '', 'l00 ', 'keys'),
  ],
};

describe('the text of a scan', () => {
  it('flows in paragraphs, with the unclear words apart', () => {
    expect(paragraphs(page)).toEqual([
      [
        { words: 'A range query can walk the leaves in', unclear: false },
        { words: 'ordcr', unclear: true },
        { words: 'without', unclear: false },
        { words: 'going back up.', unclear: false },
      ],
      [
        { words: 'l00', unclear: true },
        { words: 'keys', unclear: false },
      ],
    ]);
    expect(paragraphs({ lines: [] })).toEqual([]);
  });

  it('is copied with its lines, and nothing is added to it', () => {
    expect(asText([page, { lines: [line(true, 'পাতা')] }])).toBe(
      'A range query can walk the leaves in ordcr without\r\ngoing back up.\r\n\r\nl00 keys\r\n\r\nপাতা\r\n',
    );
  });

  it('knows whether there is anything to look for', () => {
    expect(hasUnclear([page])).toBe(true);
    expect(hasUnclear([{ lines: [line(true, 'clear')] }])).toBe(false);
  });
});

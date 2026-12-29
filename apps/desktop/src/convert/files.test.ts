import { describe, expect, it } from 'vitest';
import type { FoundFile, JobState } from '../core/core';
import { formatOfName } from '../core/formats';
import {
  add,
  again,
  aloud,
  belt,
  chooseAll,
  groups,
  headline,
  hear,
  mainAction,
  nextButton,
  noteFor,
  phase,
  type Row,
  rowText,
  start,
  story,
} from './files';

const file = (name: string, over: Partial<FoundFile> = {}): FoundFile => ({
  path: `C:\\Photos\\${name}`,
  name,
  bytes: 3_250_000,
  format: formatOfName(name),
  trouble: null,
  ...over,
});

const rows = (...names: string[]): Row[] =>
  add(
    [],
    names.map((n) => file(n)),
  ).rows;
const inState = (row: Row | undefined, state: JobState): Row => {
  if (!row) throw new Error('no row');
  return { ...row, job: row.key, state };
};
const done: JobState = { is: 'done', path: 'C:\\Photos\\a.jpg', proof: 'Checked.', notes: [] };
const failed: JobState = {
  is: 'failed',
  reason: 'This file is damaged or cut off.',
  next: 'other-copy',
  log: '',
};

describe('adding files', () => {
  it('offers the most likely format first', () => {
    expect(rows('a.heic', 'b.mkv', 'c.wav').map((r) => r.to)).toEqual(['jpg', 'mp4', 'mp3']);
  });

  it('leaves out what it does not know, and says so', () => {
    const { rows, leftOut } = add(
      [],
      [
        file('a.jpg'),
        file('notes.docx', { trouble: 'unknown' }),
        file('album', { trouble: 'folder' }),
        file('b.jpg', { trouble: 'empty' }),
      ],
    );
    expect(rows).toHaveLength(1);
    expect(leftOut).toBe(
      'Left out: notes.docx, because this room only knows photos, videos and sound. ' +
        'album, because it is a folder. b.jpg, because it is empty.',
    );
  });

  it('keeps the list of what was left out short', () => {
    const many = Array.from({ length: 9 }, (_, i) => file(`${i}.docx`, { trouble: 'unknown' }));
    expect(add([], many).leftOut).toBe(
      'Left out: 9 files, because this room only knows photos, videos and sound.',
    );
  });

  it('does not add the same file twice while it waits', () => {
    const first = rows('a.jpg');
    expect(add(first, [file('a.jpg')]).rows).toHaveLength(1);
  });

  it('puts finished files away when new ones come, but not while others still run', () => {
    const [a, b] = rows('a.jpg', 'b.jpg');
    const finished = [inState(a, done), inState(b, failed)];
    expect(add(finished, [file('c.jpg')]).rows.map((r) => r.file.name)).toEqual(['c.jpg']);
    const running = [inState(a, done), inState(b, { is: 'running', share: 0 })];
    expect(add(running, [file('c.jpg')]).rows).toHaveLength(3);
  });

  it('gives every row its own key', () => {
    const first = rows('a.jpg', 'b.jpg');
    const all = add(first, [file('c.jpg'), file('d.jpg')]).rows;
    expect(new Set(all.map((r) => r.key)).size).toBe(4);
  });
});

describe('what the panel says', () => {
  const [a, b, c] = rows('a.jpg', 'b.mkv', 'c.png');
  const said = (list: Row[]) => [
    phase(list),
    headline(list),
    story(list, 'winter', null),
    mainAction(list),
  ];

  it('while files wait', () => {
    expect(said([])).toEqual([
      'empty',
      'Bring something in',
      'Photos, videos, sound. They never leave this PC.',
      'Choose files',
    ]);
    expect(said(rows('a.jpg'))).toEqual([
      'ready',
      '1 file to convert',
      'Drop more anywhere. Originals are never changed.',
      'Convert it',
    ]);
    expect(mainAction(rows('a.jpg', 'b.jpg', 'c.jpg'))).toBe('Convert all 3');
  });

  it('while they are converted', () => {
    const list = [
      inState(a, done),
      inState(b, { is: 'running', share: 0.4 }),
      inState(c, { is: 'queued' }),
    ];
    expect(said(list)).toEqual([
      'busy',
      'Converting 3 files',
      'You can keep working. Outside, the snow is resting too.',
      'Stop all',
    ]);
    expect(story(list, 'summer', null)).toContain('the breeze');
    expect(headline([inState(a, { is: 'checking' })])).toBe('Converting your file');
    expect(mainAction([inState(a, { is: 'checking' })])).toBe('Stop');
  });

  it('when all have ended', () => {
    expect(said([inState(a, done), inState(c, done)])).toEqual([
      'done',
      'Both files are ready',
      'Saved next to the originals.',
      'Convert something else',
    ]);
    expect(headline([inState(a, done), inState(b, failed), inState(c, done)])).toBe(
      '2 of 3 are ready',
    );
    expect(story([inState(a, done)], 'winter', 'D:\\New files')).toBe('Saved in New files.');
    const pasted = {
      ...inState(c, { ...done, path: 'C:\\Users\\Sam\\Pictures\\Pasted picture.jpg' }),
      file: {
        ...file('Pasted picture.png'),
        path: 'C:\\Data\\7\\Pasted picture.png',
      } as Row['file'],
    };
    expect(story([pasted], 'winter', null)).toBe('Saved in Pictures.');
    expect(story([inState(a, done), pasted], 'winter', null)).toBe(
      'Saved next to the originals, and the pasted picture in Pictures.',
    );
    const none = [inState(a, failed)];
    expect(headline(none)).toBe('Your file is not ready');
    expect(story(none, 'winter', null)).toBe('Nothing was saved. Your original is safe.');
    const stopped = [inState(a, { is: 'cancelled' }), inState(b, { is: 'cancelled' })];
    expect(headline(stopped)).toBe('Stopped');
    expect(story(stopped, 'winter', null)).toBe('Nothing was saved. Your originals are safe.');
  });

  it('when more files came during the work', () => {
    const list = [inState(a, done), ...rows('x.jpg', 'y.jpg')];
    expect([phase(list), headline(list), mainAction(list)]).toEqual([
      'ready',
      '2 more files to convert',
      'Convert 2 more',
    ]);
    // They need not wait for the others.
    const early = [inState(a, { is: 'checking' }), ...rows('x.jpg')];
    expect([phase(early), headline(early), mainAction(early)]).toEqual([
      'busy',
      'Converting your file',
      'Convert 1 more',
    ]);
  });
});

describe('what a row says', () => {
  const [a] = rows('a.heic');
  const says = (state: JobState) => rowText(inState(a, state));

  it('before and during the work', () => {
    expect(rowText(rows('a.heic')[0] as Row)).toBe('3.2 MB');
    const [wrong] = add([], [file('b.jpg', { format: 'png' })]).rows;
    expect(rowText(wrong as Row)).toBe('3.2 MB. The name says JPG, but it is really PNG.');
    const [other] = add([], [file('c.jpeg', { format: 'jpg' })]).rows;
    expect(rowText(other as Row)).toBe('3.2 MB');
    expect(says({ is: 'queued' })).toBe('Waiting for its turn');
    // No number from the engine, so none is made up.
    expect(says({ is: 'running', share: 0 })).toBe('Converting to JPG');
    expect(says({ is: 'running', share: 0.439 })).toBe('Converting to JPG, 43%');
    expect(says({ is: 'checking' })).toBe('Checking it against the original');
  });

  it('after it', () => {
    expect(says({ ...done, notes: ['The first picture was taken.'] } as JobState)).toBe(
      'Checked. The first picture was taken.',
    );
    expect(says(failed)).toBe(
      'Not saved. This file is damaged or cut off. If you have another copy, try that one. ' +
        'Your original is safe.',
    );
    expect(says({ ...failed, next: 'again' } as JobState)).toBe(
      'Not saved. This file is damaged or cut off. Your original is safe.',
    );
    expect(says({ is: 'cancelled' })).toBe('Stopped. Your original is safe.');
  });
});

describe('starting', () => {
  it('gives every waiting file a job of its own', () => {
    const [a, b, c] = rows('a.heic', 'b.mkv', 'c.png');
    const { rows: next, wishes } = start([inState(a, done), b as Row, c as Row], true);
    expect(wishes.map(({ path, to, smallest }) => [path, to, smallest])).toEqual([
      ['C:\\Photos\\b.mkv', 'mp4', true],
      // Only a video can be packed smaller.
      ['C:\\Photos\\c.png', 'jpg', false],
    ]);
    expect(next.map((r) => r.state.is)).toEqual(['done', 'queued', 'queued']);
    expect(next.slice(1).map((r) => r.job)).toEqual(wishes.map((w) => w.job));
  });

  it('gives a second try a new number, so late news about the first cannot reach it', () => {
    const [a] = rows('a.heic');
    const once = inState(a, failed);
    const { rows: next, wishes } = again([once], once.key, 'png', false);
    expect(wishes).toHaveLength(1);
    expect(next[0]).toMatchObject({ to: 'png', state: { is: 'queued' } });
    expect(hear(next, [{ job: once.job as number, state: done }])).toEqual(next);
  });
});

describe('what is read aloud', () => {
  const [a, b, c] = rows('a.heic', 'b.mkv', 'c.png') as [Row, Row, Row];
  const busy = [inState(a, { is: 'checking' }), inState(b, { is: 'queued' }), c];

  it('names a file that has ended while others go on', () => {
    const next = [inState(a, done), inState(b, { is: 'queued' }), c];
    expect(aloud(busy, next)).toBe('a.heic is ready.');
    const lost = [inState(a, failed), inState(b, { is: 'queued' }), c];
    expect(aloud(busy, lost)).toBe(`a.heic: ${rowText(lost[0] as Row)}`);
  });

  it('leaves progress and the last file to the title', () => {
    expect(aloud(busy, busy)).toBe('');
    expect(aloud([inState(a, { is: 'checking' })], [inState(a, done)])).toBe('');
  });
});

describe('which note is heard', () => {
  const [a, b] = rows('a.heic', 'b.mkv') as [Row, Row];
  const works = (row: Row) => inState(row, { is: 'checking' });

  it('is one for a file that passed, and two for the end', () => {
    expect(noteFor([works(a), works(b)], [inState(a, done), works(b)])).toBe('one');
    expect(noteFor([inState(a, done), works(b)], [inState(a, done), inState(b, done)])).toBe('two');
    // One of them is ready, so the end is still good news.
    expect(noteFor([inState(a, done), works(b)], [inState(a, done), inState(b, failed)])).toBe(
      'two',
    );
  });

  it('is none when there is nothing to be glad about', () => {
    expect(noteFor([works(a), works(b)], [inState(a, failed), works(b)])).toBe(null);
    expect(noteFor([works(a)], [inState(a, failed)])).toBe(null);
    expect(noteFor([works(a)], [inState(a, { is: 'cancelled' })])).toBe(null);
    expect(noteFor([inState(a, done)], [])).toBe(null);
    expect(noteFor([], [a])).toBe(null);
  });
});

describe('many files at once', () => {
  it('offers one choice for four or more of a kind', () => {
    expect(groups(rows('a.jpg', 'b.jpg', 'c.jpg', 'd.mkv'))).toEqual([]);
    const list = rows('a.heic', 'b.jpg', 'c.png', 'd.heic', 'e.mkv');
    const [group] = groups(list);
    expect(group?.name).toBe('All 4 pictures to');
    expect(group?.targets).toContain('jpg');
    // They have different targets now, so none is shown as the choice.
    expect(group?.to).toBe(null);
  });

  it('changes only what can become that', () => {
    const list = chooseAll(rows('a.heic', 'b.jpg', 'c.png', 'd.mkv'), 'picture', 'jpg');
    // A JPG cannot become a JPG, so it keeps its own choice.
    expect(list.map((r) => r.to)).toEqual(['jpg', 'png', 'jpg', 'mp4']);
  });
});

describe('news from the core', () => {
  it('reaches the right row and leaves the others as they are', () => {
    const list = rows('a.jpg', 'b.jpg').map((r) => ({ ...r, job: r.key + 70 }));
    const first = list[0];
    const next = hear(list, [{ job: (list[1]?.key ?? 0) + 70, state: done }]);
    expect(next[1]?.state).toEqual(done);
    // The same object, so React does not draw it again.
    expect(next[0]).toBe(first);
  });

  it('does not bring back a job that has ended', () => {
    const [a] = rows('a.jpg');
    const ended = [inState(a, done)];
    expect(hear(ended, [{ job: ended[0]?.job ?? 0, state: { is: 'checking' } }])).toEqual(ended);
  });
});

describe('the next step after a failure', () => {
  const [photo, film, flat] = rows('a.heic', 'b.avi', 'c.jpg');
  const step = (row: Row | undefined, next: 'again' | 'other-format' | 'other-copy' | 'engine') =>
    nextButton(inState(row, { ...failed, next } as JobState));

  it('names what will happen', () => {
    expect(step(photo, 'again')).toEqual({ label: 'Try again', does: 'again' });
    expect(step(film, 'other-format')).toEqual({ label: 'Try MKV', does: 'again', to: 'mkv' });
    expect(step(photo, 'other-format')).toEqual({ label: 'Try PNG', does: 'again', to: 'png' });
    // A JPG that could not become a PNG. "Try JPG" would be no help.
    expect(step(flat, 'other-format')).toEqual({ label: 'Try WebP', does: 'again', to: 'webp' });
    expect(step(photo, 'engine')).toEqual({ label: 'What to do', does: 'engine' });
    expect(step(photo, 'other-copy')).toBe(null);
  });
});

describe('the belt', () => {
  it('shows the old type until a file has passed', () => {
    const [a, b, c, d] = rows('a.heic', 'b.mkv', 'c.png', 'd.wav');
    const list = [
      inState(a, done),
      inState(b, { is: 'running', share: 0.3 }),
      inState(c, failed),
      inState(d, { is: 'queued' }),
    ];
    expect(belt(list).map((f) => [f.label, f.state])).toEqual([
      ['JPG', 'passed'],
      ['MKV', 'working'],
      ['PNG', 'failed'],
      ['WAV', 'waiting'],
    ]);
  });
});

import { describe, expect, it } from 'vitest';
import { commands, search } from './commands';

const found = (typed: string) => search(commands('winter', false), typed).map((c) => c.name);

describe('the Ctrl K box', () => {
  it('suggests the most likely things first', () => {
    expect(found('').slice(0, 3)).toEqual([
      'Convert photos to JPG',
      'Convert videos to MP4',
      'Take the sound out of a video',
    ]);
  });

  it('understands from what to what', () => {
    expect(found('mkv to mp4')).toEqual(['Convert videos to MP4']);
    expect(found('mp4 to mkv')).toEqual(['Convert videos to MKV']);
    expect(found('HEIC to jpeg')).toEqual(['Convert photos to JPG']);
    expect(found('wav to mp3')).toEqual(['Convert sound to MP3']);
    expect(found('avi to mp3')).toEqual(['Take the sound out of a video']);
    expect(found('lecture video to audio')).toEqual([]);
    expect(found('video to audio')[0]).toBe('Take the sound out of a video');
    expect(found('mov to gif')).toEqual(['Make a GIF from a video']);
  });

  it('never offers what the core cannot do', () => {
    expect(found('mp3 to mp4')).toEqual([]);
    expect(found('jpg to heic')).toEqual([]);
    expect(found('jpg to jpg')).toEqual([]);
  });

  it('finds things while a word is still being typed', () => {
    expect(found('mkv t')[0]).toBe('Convert videos to MP4');
    expect(found('mkv to')).toContain('Convert videos to WebM');
    expect(found('phot')[0]).toBe('Convert photos to JPG');
    expect(found('  summ ')).toEqual(['Switch to summer']);
  });

  it('knows what comes later, and says when', () => {
    const [first] = search(commands('winter', false), 'pdf');
    expect(first?.name).toBe('Join, split and shrink PDFs');
    expect(first?.side).toBe('Comes in 0.2');
    expect(first?.does).toEqual({ is: 'open', tool: 'documents' });
    expect(found('deadlines')).toEqual(['Remind you of deadlines']);
  });

  it('offers the other season', () => {
    const [season] = search(commands('summer', false), 'winter');
    expect(season?.does).toEqual({ is: 'season', season: 'winter' });
  });

  it('leads to the past jobs and to the settings', () => {
    expect(found('')).toContain('See past jobs');
    expect(found('hist')[0]).toBe('See past jobs');
    expect(found('folder')).toContain('Open the settings');
    expect(found('licence')).toContain('Open the settings');
  });

  it('turns the sound on, or off when it is on', () => {
    expect(found('sound on')).toContain('Turn the sound on');
    const [off] = search(commands('winter', true), 'mute');
    expect(off?.does).toEqual({ is: 'sound', on: false });
  });

  it('is honest when nothing matches', () => {
    expect(found('bake a cake')).toEqual([]);
    expect(found('.*')).toEqual([]);
  });
});

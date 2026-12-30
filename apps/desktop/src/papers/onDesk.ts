import { useMemo } from 'react';
import { passed } from '../jobs';
import type { DeskPaper, DeskState } from '../scene/desk';
import { type PaperJob, phase, type Sheet, takes, type Wanted } from './papers';
import type { Papers } from './usePapers';

const ENDINGS: Record<Sheet['is'], string> = {
  pdf: 'PDF',
  word: 'DOCX',
  excel: 'XLSX',
  powerpoint: 'PPTX',
  photo: 'JPG',
};

const stem = (name: string) => name.replace(/\.[^.]+$/, '');

const paper = ({ key, is, about, file }: Sheet): DeskPaper => ({
  id: String(key),
  name: stem(file.name),
  label: about?.scan
    ? 'SCAN'
    : is === 'photo'
      ? (file.format ?? 'jpg').toUpperCase().slice(0, 4)
      : ENDINGS[is],
});

/** What the new file is called on its sheet. */
function madeBy({ work }: PaperJob): string {
  if (work.does === 'to-word') return 'DOCX';
  if (work.does === 'read') return work.pdf ? 'PDF' : 'TEXT';
  if (work.does === 'pictures') return work.to.toUpperCase();
  return 'PDF';
}

/**
 * The office in the house, from the person's real papers. It changes only when the work begins and
 * when all of it is over, so the house does not disturb it.
 */
export function onDesk(
  sheets: readonly Sheet[],
  jobs: readonly PaperJob[],
  wanted: Wanted,
): DeskState {
  const those = sheets.filter((sheet) => takes(wanted, sheet));
  const good = phase(sheets, jobs) === 'done' ? jobs.filter(passed) : [];
  const [first] = good;
  const made = first
    ? Array.from({ length: first.work.does.startsWith('split') ? 2 : 1 }, (_, i) => ({
        id: `made ${first.job} ${i}`,
        label: madeBy(first),
        name: first.state.is === 'done' ? stem(first.state.path.split('\\').at(-1) ?? '') : '',
      }))
    : [];
  return {
    papers: (those.length > 0 ? those : sheets).slice(0, 3).map(paper),
    made,
    bound: first?.wanted === 'join' || first?.wanted === 'album',
    scans: wanted === 'read' && those.length > 0,
  };
}

/** The same object as long as nothing on the desk is different, so that the house is not drawn. */
export function useDesk({ sheets, jobs, wanted }: Pick<Papers, 'sheets' | 'jobs' | 'wanted'>) {
  const key = JSON.stringify(onDesk(sheets, jobs, wanted));
  return useMemo(() => JSON.parse(key) as DeskState, [key]);
}

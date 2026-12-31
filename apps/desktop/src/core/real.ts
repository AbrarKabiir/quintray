import { Channel, invoke } from '@tauri-apps/api/core';
import { keepBrowserOut } from './browser';
import type { Core, Drag, JobNews, Start } from './core';

/**
 * Commands run side by side in Rust, so one that was sent later can be done first. In here each one
 * waits for the one before.
 */
function inTurn() {
  let last: Promise<unknown> = Promise.resolve();
  return <T>(work: () => Promise<T>): Promise<T> => {
    const next = last.then(work, work);
    last = next;
    return next;
  };
}
const forJobs = inTurn();
const forSettings = inTurn();

/** The page counts its jobs from 1. If it is loaded again, no number may be used a second time. */
const BASE = Math.floor(performance.timeOrigin) * 1000;

function listeners<T>() {
  const all = new Set<(news: T) => void>();
  return {
    tell: (news: T) => {
      for (const listener of all) listener(news);
    },
    add: (listener: (news: T) => void) => {
      all.add(listener);
      return () => void all.delete(listener);
    },
  };
}
const jobs = listeners<JobNews[]>();
const drags = listeners<Drag>();
const closing = listeners<null>();

const numbered = <T extends { job: number }>(wish: T): T => ({ ...wish, job: BASE + wish.job });

/** The program behind the window. Each name is a command in `src-tauri/src/commands.rs`. */
export const core: Core = {
  start: () => {
    keepBrowserOut();
    return invoke<Start>('start', {
      jobs: new Channel<JobNews[]>((news) =>
        jobs.tell(news.map(({ job, state }) => ({ job: job - BASE, state }))),
      ),
      drags: new Channel<Drag>(drags.tell),
      closing: new Channel<null>(closing.tell),
    });
  },
  look: (paths) => invoke('look', { paths }),
  chooseFiles: (room) => invoke('choose_files', { room }),
  paste: () => invoke('paste'),
  convert: (wishes) => forJobs(() => invoke('convert', { wishes: wishes.map(numbered) })),
  work: (wishes) => forJobs(() => invoke('work', { wishes: wishes.map(numbered) })),
  glance: (path) => invoke('glance', { path }),
  drawPages: (path, first, count, dpi) => invoke('draw_pages', { path, first, count, dpi }),
  office: () => invoke('office'),
  languages: () => invoke('languages'),
  showLanguages: () => void invoke('show_languages'),
  limits: () => invoke('limits'),
  saveLimits: (all) => invoke('save_limits', { all }),
  resetLimits: () => invoke('reset_limits'),
  copyText: (text) => invoke('copy_text', { text }),
  cancel: (job) => void forJobs(() => invoke('cancel', { job: BASE + job })),
  cancelAll: () => void forJobs(() => invoke('cancel_all')),
  show: (path) => void invoke('show', { path }),
  folders: (paths) => invoke('folders', { paths }),
  packList: (root, putBack) => invoke('pack_list', { root, putBack }),
  packName: (pattern, words) => invoke('pack_name', { pattern, words }),
  chooseFolder: (what) => invoke('choose_folder', { what }),
  save: (settings) => forSettings(() => invoke('save', { settings })),
  engines: () => invoke('engines'),
  showLicences: () => void invoke('show_licences'),
  history: () => invoke('history'),
  forgetHistory: () => invoke('forget_history'),
  onJobs: jobs.add,
  onDrag: drags.add,
  onClosing: closing.add,
  close: () => void invoke('close'),
  stayOpen: () => void invoke('stay_open'),
};

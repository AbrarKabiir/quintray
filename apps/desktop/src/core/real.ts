import { Channel, invoke } from '@tauri-apps/api/core';
import { keepBrowserOut } from './browser';
import type { Core, Drag, IndexNews, JobNews, Start } from './core';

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
const forFolders = inTurn();
const forStudy = inTurn();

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
const index = listeners<IndexNews>();
let lastOfIndex: IndexNews = { is: 'rest' };
index.add((news) => {
  lastOfIndex = news;
});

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
      index: new Channel<IndexNews>(index.tell),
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
  searched: () => forFolders(() => invoke('searched')),
  addFolders: (paths) => forFolders(() => invoke('add_folders', { paths })),
  removeFolder: (id) => forFolders(() => invoke('remove_folder', { id })),
  readPhotos: (id, yes) => forFolders(() => invoke('read_photos', { id, yes })),
  dayFirst: (yes) => forFolders(() => invoke('day_first', { yes })),
  photosAreIn: (languages) => forFolders(() => invoke('photos_are_in', { languages })),
  forgetEverything: () => forFolders(() => invoke('forget_everything')),
  notSearched: (id) => invoke('not_searched', { id }),
  search: (asked, most) => invoke('search', { asked, most }),
  seeFound: (path, spot, asked) => invoke('see_found', { path, spot, asked }),
  pictureOfFound: (path, spot, asked) => invoke('picture_of_found', { path, spot, asked }),
  openFound: (path) => invoke('open_found', { path }),
  pauseIndex: (yes) => void forFolders(() => invoke('pause_index', { yes })),
  lookAgain: () => void invoke('look_again'),
  studyDay: () => forStudy(() => invoke('study_day')),
  answerCard: (id, grade) => forStudy(() => invoke('answer_card', { id, grade })),
  takeBack: () => forStudy(() => invoke('take_back')),
  compare: (id, said) => invoke('compare', { id, said }),
  answeredToday: () => forStudy(() => invoke('answered_today')),
  setAim: (aim) => forStudy(() => invoke('set_aim', { aim })),
  cards: (asked, skip, most) => forStudy(() => invoke('cards', { asked, skip, most })),
  addCard: (words, place) => forStudy(() => invoke('add_card', { words, place })),
  changeCard: (id, words) => forStudy(() => invoke('change_card', { id, words })),
  deleteCard: (id) => forStudy(() => invoke('delete_card', { id })),
  bringBackCard: (id) => forStudy(() => invoke('bring_back_card', { id })),
  cardPage: (id) => invoke('card_page', { id }),
  importCards: (path) => forStudy(() => invoke('import_cards', { path })),
  exportCards: (folder) => forStudy(() => invoke('export_cards', { folder })),
  makeExercise: (topic) => invoke('make_exercise', { topic }),
  checkExercise: (topic, seed, said) =>
    forStudy(() => invoke('check_exercise', { topic, seed, said })),
  deadlines: () => forStudy(() => invoke('deadlines')),
  importDeadlines: (path) => forStudy(() => invoke('import_deadlines', { path })),
  finishDeadline: (id, yes) => forStudy(() => invoke('finish_deadline', { id, yes })),
  leaveOutDeadline: (id, yes) => forStudy(() => invoke('leave_out_deadline', { id, yes })),
  chooseFolder: (what) => invoke('choose_folder', { what }),
  save: (settings) => forSettings(() => invoke('save', { settings })),
  engines: () => invoke('engines'),
  showLicences: () => void invoke('show_licences'),
  history: () => invoke('history'),
  forgetHistory: () => invoke('forget_history'),
  onJobs: jobs.add,
  onIndex: (listener) => {
    listener(lastOfIndex);
    return index.add(listener);
  },
  onDrag: drags.add,
  onClosing: closing.add,
  close: () => void invoke('close'),
  stayOpen: () => void invoke('stay_open'),
};

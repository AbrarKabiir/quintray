import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { type Desk, ENDED, press, title } from '../app/desk';
import { expect, Quintray } from '../app/quintray';
import { drop } from '../app/windows';
import { imports, isInWindows } from './imports';

/** What a finished Quintray has to have and to do, wherever it lies. */

/** Everything in a folder, with paths as in `engines/ffmpeg/ffmpeg.exe`. */
const all = (folder: string): string[] =>
  readdirSync(folder, { recursive: true, encoding: 'utf8' }).map((it) => it.replaceAll('\\', '/'));

/** What a new PC has: no engines from the build, and no folder of a programmer in the PATH. */
export const plainPc = (data: string): NodeJS.ProcessEnv => {
  const env: NodeJS.ProcessEnv = { ...process.env, QUINTRAY_DATA_DIR: data };
  delete env.QUINTRAY_ENGINES;
  const windows = process.env.SystemRoot ?? 'C:\\Windows';
  return { ...env, PATH: `${windows}\\System32;${windows}` };
};

export function hasWhatItNeeds(home: string): void {
  const files = all(home);
  expect(files).toEqual(
    expect.arrayContaining([
      'quintray-desktop.exe',
      'quintray.exe',
      'quintray-pages.exe',
      'quintray-office.exe',
      'engines/ffmpeg/ffmpeg.exe',
      'engines/ffmpeg/ffprobe.exe',
      'engines/imagemagick/magick.exe',
      'engines/imagemagick/policy.xml',
      'engines/qpdf/qpdf.exe',
      'engines/pdfium/pdfium.dll',
      'engines/tesseract/tesseract.exe',
      'engines/tesseract/tessdata/eng.traineddata',
      'engines/tesseract/tessdata/ben.traineddata',
      'engines/tesseract/tessdata/osd.traineddata',
      'licences/README.txt',
      'licences/Quintray.txt',
      'licences/FFmpeg.txt',
      'licences/ImageMagick.txt',
      'licences/ImageMagick notices.txt',
      'licences/qpdf.txt',
      'licences/PDFium.txt',
      'licences/Tesseract.txt',
      'licences/Fonts.txt',
      'licences/Libraries.txt',
    ]),
  );
  // Nothing of the build is in there.
  expect(files.filter((name) => /\.(pdb|d|lib|map|ts|rs|partial)$/.test(name))).toEqual([]);

  const missing = files
    .filter((name) => /\.(exe|dll)$/i.test(name))
    .flatMap((name) => {
      const beside = readdirSync(path.dirname(path.join(home, name))).map((it) => it.toLowerCase());
      return imports(path.join(home, name))
        .filter((library) => !isInWindows(library) && !beside.includes(library))
        .map((library) => `${name} needs ${library}`);
    });
  expect(missing, 'a new PC does not have these').toEqual([]);

  const libraries = readFileSync(path.join(home, 'licences/Libraries.txt'), 'utf8');
  for (const name of ['tauri 2.', 'rusqlite 0.', 'react 19.', 'three 0.180.0', 'motion 15.']) {
    expect(libraries).toContain(name);
  }
}

export function convertsOnTheCommandLine(home: string, desk: Desk, data: string): void {
  const run = (...args: string[]) =>
    spawnSync(path.join(home, 'quintray.exe'), args, { env: plainPc(data), encoding: 'utf8' });
  const picture = run('convert', desk.copy('photo.heic'), '--to', 'jpg');
  expect(picture.stderr).toBe('Your file is ready.\n');
  expect(picture.status).toBe(0);
  const film = run('convert', desk.copy('clip.avi'), '--to', 'mp4');
  expect(film.stderr).toBe('Your file is ready.\n');
  expect(film.status).toBe(0);
  for (const name of ['photo.jpg', 'clip.mp4']) {
    expect(statSync(desk.path(name)).size).toBeGreaterThan(1000);
  }
}

/** Each of these needs another engine, or another of our own programs. */
export function worksOnDocuments(home: string, desk: Desk, data: string): void {
  const run = (...args: string[]) => {
    const { status, stderr } = spawnSync(path.join(home, 'quintray.exe'), args, {
      env: plainPc(data),
      encoding: 'utf8',
    });
    expect(status, stderr).toBe(0);
  };
  const [text, scan] = [desk.copy('notes.pdf'), desk.copy('scan.pdf')];
  run('join', text, scan);
  run('pictures', text);
  run('read', scan, '--language', 'eng,ben');
  expect(desk.made().length).toBeGreaterThanOrEqual(3 + 2);
}

/** Each kind of limit, the notes in a photo, and an assignment with something that stays at home. */
export function getsFilesReady(home: string, desk: Desk, data: string): void {
  const run = (...args: string[]) => {
    const { status, stdout, stderr } = spawnSync(path.join(home, 'quintray.exe'), args, {
      env: plainPc(data),
      encoding: 'utf8',
      cwd: desk.folder,
    });
    expect(status, stderr).toBe(0);
    return stdout;
  };
  const light = desk.photo('night.jpg');
  const made = run('fit', light, '--under', '500kb').trim();
  expect(statSync(path.resolve(desk.folder, made)).size).toBeLessThanOrEqual(500_000);
  run('clean', desk.copy('photo.jpg', 'home.jpg'));

  mkdirSync(desk.path('lab'));
  writeFileSync(desk.path('lab/main.c'), 'int main(void) { return 0; }\n');
  writeFileSync(desk.path('lab/.env'), 'PASSWORD=made-up\n');
  expect(run('pack', 'lab', '--name', 'CSE321_lab2')).toContain('CSE321_lab2.zip');
  // The one of Windows. Another `tar` may come first in the PATH.
  const tar = path.join(process.env.SystemRoot ?? 'C:/Windows', 'System32/tar.exe');
  const inside = execFileSync(tar, ['-tf', desk.path('CSE321_lab2.zip')], { encoding: 'utf8' });
  expect(inside).toContain('main.c');
  expect(inside).not.toContain('.env');
}

/** The words of a PDF, a Word file, a chat and a photo. Each of them needs another reader. */
export function findsWords(home: string, desk: Desk, data: string): void {
  const run = (...args: string[]) => {
    const { status, stdout, stderr } = spawnSync(path.join(home, 'quintray.exe'), args, {
      env: plainPc(data),
      encoding: 'utf8',
    });
    expect(status, stderr).toBe(0);
    return stdout;
  };
  const folder = desk.project('Notes', {
    'WhatsApp Chat with Nadia.txt': '12/03/2026, 21:14 - Nadia: bring the planner\n',
  });
  desk.copy('notes.pdf', 'Notes/notes.pdf');
  desk.copy('letter.docx', 'Notes/letter.docx');
  desk.copy('scan.pdf', 'Notes/scan.pdf');
  run('folders', 'add', folder, '--photos');
  run('index');
  const found = run('find', 'planner');
  for (const name of ['notes.pdf', 'letter.docx', 'WhatsApp Chat with Nadia.txt'])
    expect(found).toContain(name);
  expect(run('find', '"without a circle"')).toContain('scan.pdf');
}

/** The cards, the exercises and the calendar. */
export function helpsToStudy(home: string, desk: Desk, data: string): void {
  const run = (...args: string[]) => {
    const { status, stdout, stderr } = spawnSync(path.join(home, 'quintray.exe'), args, {
      env: plainPc(data),
      encoding: 'utf8',
      input: '\n',
    });
    expect(status, stderr).toBe(0);
    return stdout;
  };
  run('cards', 'import', desk.write('os.txt', 'What is a deadlock?\tTwo wait for each other.\n'));
  expect(run('cards', 'list')).toContain('What is a deadlock?');
  // A zone that only Windows can name.
  const lines = ['BEGIN:VCALENDAR', 'BEGIN:VEVENT', 'UID:1', 'SUMMARY:Lab 3'];
  const day = new Date(Date.now() + 3 * 86_400_000).toISOString().slice(0, 10).replaceAll('-', '');
  lines.push(`DTSTART;TZID=Bangladesh Standard Time:${day}T235900`, 'END:VEVENT', 'END:VCALENDAR');
  run('deadlines', 'import', desk.write('moodle.ics', lines.join('\r\n')));
  expect(run('deadlines')).toContain('Lab 3');
}

export async function convertsInTheWindow(home: string, desk: Desk): Promise<void> {
  const app = await Quintray.open({ installed: path.join(home, 'quintray-desktop.exe') });
  try {
    await expect(title(app)).toHaveText('Come in');
    await expect(app.page.locator('.panel')).toContainText('ImageMagick 7.1.2');
    await expect(app.page.locator('.panel')).toContainText('FFmpeg 9.1');
    drop(app, desk.copy('photo.png'), desk.copy('tone.wav'));
    await press(app, 'Convert all 2');
    await expect(title(app)).toHaveText('Both files are ready', { timeout: ENDED });
    await app.page.screenshot({ path: 'test-results/real/installed.png' });
  } finally {
    await app.close();
  }
}

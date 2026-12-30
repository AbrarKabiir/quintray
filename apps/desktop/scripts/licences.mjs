// Writes the licence texts of everything that is inside the installer into one folder.
// It stops when a library has a licence that does not go with the GPL, or no text to be found.
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';

const APP = path.resolve(import.meta.dirname, '..');
const ROOT = path.resolve(APP, '../..');
/** The licence texts of the libraries beside Tesseract, which its installer leaves out. */
const BESIDE_TESSERACT = path.join(ROOT, 'licences/tesseract');
const LINE = `\n${'='.repeat(80)}\n`;

/** Each of these may be part of a program under the GPL, version 3. */
const FINE = new Set([
  ...['0BSD', 'Apache-2.0', 'BSD-2-Clause', 'BSD-3-Clause', 'BSL-1.0', 'CC0-1.0', 'ISC', 'MIT'],
  ...['MIT-0', 'MPL-2.0', 'OFL-1.1', 'Unicode-3.0', 'Unlicense', 'Zlib'],
]);

const read = (...parts) => readFileSync(path.join(...parts), 'utf8').replaceAll('\r\n', '\n');

const textsIn = (folder) =>
  readdirSync(folder, { withFileTypes: true })
    .filter(
      (it) => it.isFile() && /^(licen[cs]e|copying|notice|unlicense|copyright)/i.test(it.name),
    )
    .map((it) => read(folder, it.name).trim());

const names = (licence) => licence.split(/\s*(?:\bOR\b|\bAND\b|\/|[()])\s*/).filter(Boolean);

/** The crates that end up in the two programs. Tools of the build are left out. */
function crates() {
  const said = execFileSync(
    'cargo',
    ['metadata', '--offline', '--format-version=1', '--filter-platform=x86_64-pc-windows-msvc'],
    { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 28 },
  );
  const { packages, resolve, workspace_members } = JSON.parse(said);
  const nodes = new Map(resolve.nodes.map((node) => [node.id, node]));
  const used = new Set();
  const visit = (id) => {
    if (used.has(id)) return;
    used.add(id);
    for (const { pkg, dep_kinds } of nodes.get(id).deps) {
      if (dep_kinds.some(({ kind }) => kind === null)) visit(pkg);
    }
  };
  workspace_members.forEach(visit);
  return packages
    .filter(({ id, source }) => used.has(id) && source)
    .map(({ name, version, license, repository, authors, manifest_path }) => ({
      name,
      version,
      licence: license ?? '',
      home: repository ?? '',
      authors: authors.map((author) => author.replace(/\s*<.*>/, '')),
      texts: textsIn(path.dirname(manifest_path)),
    }));
}

/** The npm packages that the page needs while it runs. The fonts have a file of their own. */
function packages() {
  const { packages: locked } = JSON.parse(read(APP, 'package-lock.json'));
  return Object.entries(locked)
    .filter(
      ([where, it]) => where && !it.dev && !it.devOptional && !/@types\/|@fontsource/.test(where),
    )
    .filter(([where, it]) => !it.optional || existsSync(path.join(APP, where)))
    .map(([where, { version, license }]) => {
      const about = JSON.parse(read(APP, where, 'package.json'));
      const { repository, author } = about;
      return {
        name: where.replace(/^.*node_modules\//, ''),
        version,
        licence: license ?? about.license ?? '',
        home: (typeof repository === 'string' ? repository : repository?.url) ?? '',
        authors: [
          typeof author === 'string' ? author.replace(/\s*[<(].*/, '') : author?.name,
        ].filter(Boolean),
        texts: textsIn(path.join(APP, where)),
      };
    });
}

const MIT = (who) => `MIT License

Copyright (c) ${who}

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge, publish, distribute,
sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT
OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;

/** What Cargo does not list, because it comes with the compiler or inside another library. */
const HIDDEN = `Also inside, and in no list:

The standard library of Rust  MIT OR Apache-2.0  https://github.com/rust-lang/rust
SQLite, inside libsqlite3-sys  Public domain  https://sqlite.org/copyright.html
The loader of Microsoft WebView2, inside webview2-com-sys  BSD-3-Clause

The licence of the loader:

Copyright (C) Microsoft Corporation. All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted
provided that the following conditions are met:

   * Redistributions of source code must retain the above copyright notice, this list of
conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above copyright notice, this list of
conditions and the following disclaimer in the documentation and/or other materials provided with
the distribution.
   * The name of Microsoft Corporation, or the names of its contributors may not be used to
endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR
IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND
FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER
IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT
OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.`;

/** Some packages name their licence but forgot the text. It is the same one in a sister package. */
function textsFor(library, all) {
  if (library.texts.length > 0) return library.texts;
  const others = all.filter((it) => it.texts.length > 0 && it.licence === library.licence);
  const sister = library.home && others.find((it) => it.home === library.home);
  if (sister) return sister.texts;
  // These two are the same word for word, whoever uses them.
  if (['BSL-1.0', 'MPL-2.0'].includes(library.licence) && others[0]) return others[0].texts;
  if (names(library.licence).includes('MIT')) {
    return [MIT(library.authors.join(', ') || `the authors of ${library.name}`)];
  }
  // alloc-stdlib and alloc-no-stdlib have the same author and the same text.
  const relative = others.find((it) => it.authors.join() === library.authors.join());
  if (relative && library.authors.length > 0) return relative.texts;
  throw new Error(`No licence text for ${library.name} ${library.version} (${library.licence})`);
}

function libraries() {
  const all = [...crates(), ...packages()].sort((a, b) => a.name.localeCompare(b.name));
  const texts = new Map();
  for (const library of all) {
    const strange = names(library.licence).filter((name) => !FINE.has(name));
    if (strange.length > 0 || !library.licence) {
      throw new Error(`${library.name} has the licence "${library.licence}". Look at it first`);
    }
    for (const text of textsFor(library, all)) {
      const key = text.replace(/\s+/g, ' ');
      const known = texts.get(key) ?? { text, users: [] };
      known.users.push(`${library.name} ${library.version}`);
      texts.set(key, known);
    }
  }
  const list = all.map((it) => `${it.name} ${it.version}  ${it.licence}  ${it.home}`.trim());
  return [
    `Quintray contains these ${all.length} libraries. Their licences follow the list.`,
    list.join('\n'),
    HIDDEN,
    ...[...texts.values()].map(({ text, users }) => `${users.join(', ')}\n\n${text}`),
  ].join(`\n${LINE}\n`);
}

const README = `Quintray is free software under the GNU General Public License, version 3 or later.
The text is in Quintray.txt. You get its source code where you got this program.

The engines are programs of their own. Quintray starts them and does not contain them.

  FFmpeg 9.1, GPL version 3. FFmpeg.txt has the licence, and what this copy was built with.
    Source code: https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz
    This copy:   https://www.gyan.dev/ffmpeg/builds/
    It is here unchanged.

  ImageMagick 7.1.2-39, ImageMagick licence. ImageMagick.txt has the licence, and
  "ImageMagick notices.txt" the ones of the libraries in it. Some of them, such as libheif
  and libde265, are under the LGPL.
    Source code: https://github.com/ImageMagick/ImageMagick/tree/7.1.2-39
    Libraries:   https://github.com/ImageMagick/ImageMagick-Windows
    The program is here unchanged. Quintray brings its own policy.xml, which switches off
    what it does not need.
    vcomp140.dll beside it is a part of Microsoft Visual C++ that Microsoft lets programs pass on.

  qpdf 12.4.4, Apache licence 2.0, in qpdf.txt.
    Source code: https://github.com/qpdf/qpdf/tree/v12.4.4
    It is here unchanged. msvcp140.dll, vcruntime140.dll and vcruntime140_1.dll beside it
    are parts of Microsoft Visual C++ that Microsoft lets programs pass on.

  PDFium chromium/8244, BSD licence. PDFium.txt has the licence and those of its libraries.
    Source code: https://pdfium.googlesource.com/pdfium/+/refs/heads/chromium/8244
    This copy:   https://github.com/bblanchon/pdfium-binaries/releases/tag/chromium%2F8244
    It is here unchanged.

  Tesseract 5.5.6 with its data for English and Bangla, Apache licence 2.0, in Tesseract.txt.
  The same file has the licences of the libraries beside it. libintl, libiconv, libidn2 and
  libunistring are under the LGPL. You may put your own version of them in their place.
    Source code: https://github.com/tesseract-ocr/tesseract/tree/5.5.6
    Languages:   https://github.com/tesseract-ocr/tessdata_best
    Libraries:   docs/SOURCES.md of Quintray has the address of each one.
    It is here unchanged.

If Microsoft Office or LibreOffice is on this PC, Quintray can ask it for help. Neither is a part
of Quintray, and neither comes with it.

Libraries.txt has everything that is built into Quintray, and Fonts.txt its two typefaces.
The window is drawn by Microsoft Edge WebView2, which is a part of Windows and has its own terms.
`;

/** One text out of many files, each under its own name. */
const together = (first, folder) =>
  [...first, ...readdirSync(folder).map((name) => path.join(folder, name))]
    .map((file) => `${path.parse(file).name}\n\n${read(file).trim()}`)
    .join(`\n${LINE}\n`);

export function writeLicences(target, engines) {
  mkdirSync(target, { recursive: true });
  const write = (name, text) =>
    writeFileSync(path.join(target, name), `${text.trim()}\n`.replaceAll('\n', '\r\n'));
  write('README.txt', README);
  write('Quintray.txt', read(ROOT, 'LICENSE'));
  write(
    'FFmpeg.txt',
    [read(engines, 'ffmpeg/README.txt'), read(engines, 'ffmpeg/LICENSE')].join(`\n${LINE}\n`),
  );
  cpSync(path.join(engines, 'imagemagick/LICENSE.txt'), path.join(target, 'ImageMagick.txt'));
  cpSync(
    path.join(engines, 'imagemagick/NOTICE.txt'),
    path.join(target, 'ImageMagick notices.txt'),
  );
  cpSync(path.join(engines, 'qpdf/LICENSE'), path.join(target, 'qpdf.txt'));
  write(
    'PDFium.txt',
    together([path.join(engines, 'pdfium/LICENSE')], path.join(engines, 'pdfium/licenses')),
  );
  write('Tesseract.txt', together([path.join(engines, 'tesseract/LICENSE')], BESIDE_TESSERACT));
  const fonts = ['@fontsource/shippori-mincho', '@fontsource-variable/instrument-sans'];
  write(
    'Fonts.txt',
    fonts.map((it) => `${it}\n\n${read(APP, 'node_modules', it, 'LICENSE')}`).join(LINE),
  );
  write('Libraries.txt', libraries());
}

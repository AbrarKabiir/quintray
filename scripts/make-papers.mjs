// Writes the documents in tests/fixtures: PDFs, scans and Office files.
// Every word in them was made up for the tests. The fonts are Instrument Sans and Noto Sans Bengali,
// both under the SIL Open Font License, which allows them inside documents.
// Usage: node scripts/make-papers.mjs
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';

const root = path.resolve(import.meta.dirname, '..');
const engines = process.env.QUINTRAY_ENGINES ?? path.resolve(root, '../tools/engines');
const folder = path.join(root, 'tests/fixtures');
const work = mkdtempSync(path.join(tmpdir(), 'quintray-papers-'));
const desktop = createRequire(path.join(root, 'apps/desktop/package.json'));
const { chromium } = desktop('@playwright/test');

const to = (name) => path.join(folder, name);
const temp = (name) => path.join(work, name);
const magick = (...args) => execFileSync(path.join(engines, 'imagemagick/magick.exe'), args);
const qpdf = (...args) => execFileSync(path.join(engines, 'qpdf/qpdf.exe'), args);

// ---- how a page looks ----

const font = (name, family) =>
  `@font-face { font-family: ${family}; font-weight: 400 700; src: url(data:font/woff2;base64,${readFileSync(desktop.resolve(name)).toString('base64')}) }`;
const STYLE = `<meta charset="utf-8"><style>
${font('@fontsource-variable/instrument-sans/files/instrument-sans-latin-wght-normal.woff2', 'Latin')}
${font('@fontsource/noto-sans-bengali/files/noto-sans-bengali-bengali-400-normal.woff2', 'Bangla')}
@page { size: A4; margin: 0 }
@page wide { size: A4 landscape; margin: 0 }
* { box-sizing: border-box }
body { margin: 0; font: 12pt/1.6 Latin, Bangla; color: #111; background: #fff }
section { width: 210mm; height: 296mm; padding: 24mm 22mm; break-after: page; overflow: hidden }
section.wide { page: wide; width: 297mm; height: 209mm }
h1 { font-size: 22pt; margin: 0 0 8mm } h2 { font-size: 15pt; margin: 8mm 0 3mm }
p { margin: 0 0 4mm }
table { border-collapse: collapse; margin: 6mm 0 } td, th { border: 1px solid #222; padding: 2mm 5mm; text-align: left }
img { width: 90mm }
</style>`;

const picture = `data:image/png;base64,${readFileSync(to('photo.png')).toString('base64')}`;
const table = (rows) =>
  `<table>${rows.map((row, i) => `<tr>${row.map((cell) => (i ? `<td>${cell}</td>` : `<th>${cell}</th>`)).join('')}</tr>`).join('')}</table>`;

const ROUTES = [
  ['Planner', 'Waiting', 'Turnaround'],
  ['First come', '17 ms', '27 ms'],
  ['Shortest job', '3 ms', '13 ms'],
  ['Round robin', '6 ms', '16 ms'],
];

const NOTES = `
<section><h1>Operating systems, week three</h1>
<p>A process is a program that is running. The system gives each one its own memory, so that a mistake in one program cannot damage another.</p>
<p>A thread is a path through a process. Threads share memory, which makes them quick to start and easy to get wrong.</p>
<h2>What to remember</h2>
<p>Switching from one process to another takes time, and nothing useful happens while it does.</p></section>
<section><h1>Choosing who goes next</h1>
<p>The planner decides which process may use the processor. These are the numbers from the lecture.</p>
${table(ROUTES)}
<p>The shortest job first gives the lowest waiting time, but nobody knows the length of a job before it ends.</p></section>
<section><h1>Memory in pages</h1>
<p>Memory is cut into pages of equal size. The picture shows four of them, each in its own colour.</p>
<img src="${picture}" alt="">
<p>A page that is not in memory is fetched from the disk, which is far slower.</p></section>`;

const BANGLA = `<section><h1>আমার খাতা</h1>
<p>আমি প্রতিদিন সকালে বই পড়ি। আজ আকাশ খুব পরিষ্কার।</p>
<p>This line is in English, and the next one is not.</p>
<p>বাংলাদেশ একটি সুন্দর দেশ।</p></section>`;

const SIDES = ['One', 'Two', 'Three'].map(
  (name, i) => `<section class="${i === 2 ? 'wide' : ''}"><h1>Page ${name}</h1><p>The number of this page is ${name.toLowerCase()}.</p></section>`,
);

// What stands on the two scanned pages and on the photo, word for word. The tests count wrong letters.
const SCAN = [
  [
    'Graphs and trees',
    'A graph is a set of points and the lines between them.',
    'A tree is a graph without a circle in it.',
    'Every tree with ten points has exactly nine lines.',
    'To visit each point once, start anywhere and mark',
    'the points you have seen before.',
    'Breadth first search finds the shortest path when',
    'every line has the same length.',
  ],
  [
    'আমার খাতা',
    'আমি প্রতিদিন সকালে বই পড়ি।',
    'আজ আকাশ খুব পরিষ্কার।',
    'বাংলাদেশ একটি সুন্দর দেশ।',
    'The last line of this page is in English.',
  ],
];
const printed = (lines) =>
  `<section style="font-size:15pt">${lines.map((line, i) => (i ? `<p>${line}</p>` : `<h1>${line}</h1>`)).join('')}</section>`;

// ---- a PDF written by hand, for what a browser does not make ----

function handmade(objects) {
  const parts = [Buffer.from('%PDF-1.7\n%\xe2\xe3\xcf\xd3\n', 'latin1')];
  let at = parts[0].length;
  const places = objects.map((object, i) => {
    const body = Buffer.concat([
      Buffer.from(`${i + 1} 0 obj\n`),
      ...[object].flat().map((part) => Buffer.from(part)),
      Buffer.from('\nendobj\n'),
    ]);
    const place = at;
    parts.push(body);
    at += body.length;
    return place;
  });
  const rows = places.map((place) => `${String(place).padStart(10, '0')} 00000 n \n`).join('');
  parts.push(
    Buffer.from(
      `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n${rows}trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${at}\n%%EOF\n`,
    ),
  );
  return Buffer.concat(parts);
}

const stream = (head, data) => [`<< ${head} /Length ${data.length} >>\nstream\n`, data, '\nendstream'];

/** One photo on each page, as a scanner writes it. */
function scanned(photos) {
  const objects = [
    '<< /Type /Catalog /Pages 2 0 R >>',
    `<< /Type /Pages /Count ${photos.length} /Kids [${photos.map((_, i) => `${3 + i * 3} 0 R`).join(' ')}] >>`,
  ];
  for (const [i, { data, width, height }] of photos.entries()) {
    const page = 3 + i * 3;
    objects.push(
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents ${page + 1} 0 R /Resources << /XObject << /Scan ${page + 2} 0 R >> >> >>`,
      stream('', Buffer.from('q 595 0 0 842 0 0 cm /Scan Do Q')),
      stream(
        `/Type /XObject /Subtype /Image /Width ${width} /Height ${height} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /DCTDecode`,
        data,
      ),
    );
  }
  return handmade(objects);
}

/** A page with a signature field. The signature itself is zeros: only that there is one matters. */
function signed() {
  const words = Buffer.from('BT /F 14 Tf 72 760 Td (This page was signed by nobody.) Tj ET');
  return handmade([
    '<< /Type /Catalog /Pages 2 0 R /AcroForm << /SigFlags 3 /Fields [6 0 R] >> >>',
    '<< /Type /Pages /Count 1 /Kids [3 0 R] >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Annots [6 0 R] /Resources << /Font << /F 5 0 R >> >> >>',
    stream('', words),
    '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>',
    '<< /Type /Annot /Subtype /Widget /FT /Sig /T (Signature) /Rect [72 600 272 660] /P 3 0 R /F 132 /V 7 0 R >>',
    `<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /ByteRange [0 0 0 0] /M (D:20260714093000Z) /Contents <${'0'.repeat(128)}> >>`,
  ]);
}

// ---- Office files: a zip with XML inside ----

function zip(files) {
  const heads = [];
  const list = [];
  let at = 0;
  for (const [name, content] of Object.entries(files)) {
    const data = Buffer.from(content);
    const packed = zlib.deflateRawSync(data, { level: 9 });
    const about = Buffer.alloc(26);
    about.writeUInt16LE(20, 0);
    about.writeUInt16LE(0x800, 2);
    about.writeUInt16LE(8, 4);
    about.writeUInt16LE(0x5cee, 8); // 14 July 2026
    about.writeUInt32LE(zlib.crc32(data), 10);
    about.writeUInt32LE(packed.length, 14);
    about.writeUInt32LE(data.length, 18);
    about.writeUInt16LE(name.length, 22);
    const place = Buffer.alloc(4);
    place.writeUInt32LE(at);
    heads.push(Buffer.from('PK\x03\x04'), about, Buffer.from(name), packed);
    list.push(Buffer.from('PK\x01\x02\x14\x00'), about, Buffer.alloc(10), place, Buffer.from(name));
    at += 30 + name.length + packed.length;
  }
  const index = Buffer.concat(list);
  const end = Buffer.alloc(22);
  end.write('PK\x05\x06', 'latin1');
  end.writeUInt16LE(Object.keys(files).length, 8);
  end.writeUInt16LE(Object.keys(files).length, 10);
  end.writeUInt32LE(index.length, 12);
  end.writeUInt32LE(at, 16);
  return Buffer.concat([...heads, index, end]);
}

const XML = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n';
const OPEN = 'http://schemas.openxmlformats.org';
const REL = `${OPEN}/officeDocument/2006/relationships`;
const types = (parts) =>
  `${XML}<Types xmlns="${OPEN}/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/>${Object.entries(
    parts,
  )
    .map(([part, type]) => `<Override PartName="/${part}" ContentType="application/vnd.openxmlformats-officedocument.${type}+xml"/>`)
    .join('')}</Types>`;
const links = (list) =>
  `${XML}<Relationships xmlns="${OPEN}/package/2006/relationships">${list
    .map(([type, target], i) => `<Relationship Id="rId${i + 1}" Type="${REL}/${type}" Target="${target}"/>`)
    .join('')}</Relationships>`;
const photo = readFileSync(to('photo.png'));

function letter() {
  const run = (text, props = '') => `<w:r><w:rPr>${props}</w:rPr><w:t xml:space="preserve">${text}</w:t></w:r>`;
  const line = (text, props) => `<w:p>${run(text, props)}</w:p>`;
  const big = '<w:b/><w:sz w:val="40"/>';
  const cell = (text) => `<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>${line(text)}</w:tc>`;
  const edge = ['top', 'left', 'bottom', 'right', 'insideH', 'insideV']
    .map((side) => `<w:${side} w:val="single" w:sz="4" w:space="0" w:color="222222"/>`)
    .join('');
  const image = `<w:p><w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="3048000" cy="2286000"/><wp:docPr id="1" name="Four corners"/><a:graphic xmlns:a="${OPEN}/drawingml/2006/main"><a:graphicData uri="${OPEN}/drawingml/2006/picture"><pic:pic xmlns:pic="${OPEN}/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="1" name="photo.png"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="3048000" cy="2286000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>`;
  const body = [
    line('A letter to nobody', big),
    line('This letter was written to test a program. It has a table, a picture and two pages.'),
    `<w:tbl><w:tblPr><w:tblW w:w="9000" w:type="dxa"/><w:tblBorders>${edge}</w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid>${ROUTES.map((row) => `<w:tr>${row.map(cell).join('')}</w:tr>`).join('')}</w:tbl>`,
    image,
    '<w:p><w:r><w:br w:type="page"/></w:r></w:p>',
    line('The second page', big),
    line('আমি প্রতিদিন সকালে বই পড়ি।', '<w:rFonts w:cs="Nirmala UI"/><w:cs/><w:lang w:bidi="bn-BD"/>'),
    line('The letter ends here.'),
  ].join('');
  return zip({
    '[Content_Types].xml': types({ 'word/document.xml': 'wordprocessingml.document.main' }),
    '_rels/.rels': links([['officeDocument', 'word/document.xml']]),
    'word/_rels/document.xml.rels': links([['image', 'media/photo.png']]),
    'word/media/photo.png': photo,
    'word/document.xml': `${XML}<w:document xmlns:w="${OPEN}/wordprocessingml/2006/main" xmlns:r="${REL}" xmlns:wp="${OPEN}/drawingml/2006/wordprocessingDrawing"><w:body>${body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr></w:body></w:document>`,
  });
}

function marks() {
  const rows = [['Course', 'Task', 'Points'], ...Array.from({ length: 12 }, (_, i) => [`Course ${1 + (i % 3)}`, `Task ${i + 1}`, 60 + i * 3])];
  const cell = (value, column, row) => {
    const place = `${'ABC'[column]}${row + 1}`;
    return typeof value === 'number'
      ? `<c r="${place}"><v>${value}</v></c>`
      : `<c r="${place}" t="inlineStr"><is><t>${value}</t></is></c>`;
  };
  const lines = rows.map((row, i) => `<row r="${i + 1}">${row.map((value, j) => cell(value, j, i)).join('')}</row>`);
  lines.push('<row r="14"><c r="A14" t="inlineStr"><is><t>Sum</t></is></c><c r="C14"><f>SUM(C2:C13)</f><v>918</v></c></row>');
  return zip({
    '[Content_Types].xml': types({
      'xl/workbook.xml': 'spreadsheetml.sheet.main',
      'xl/worksheets/sheet1.xml': 'spreadsheetml.worksheet',
    }),
    '_rels/.rels': links([['officeDocument', 'xl/workbook.xml']]),
    'xl/_rels/workbook.xml.rels': links([['worksheet', 'worksheets/sheet1.xml']]),
    'xl/workbook.xml': `${XML}<workbook xmlns="${OPEN}/spreadsheetml/2006/main" xmlns:r="${REL}"><sheets><sheet name="Marks" sheetId="1" r:id="rId1"/></sheets></workbook>`,
    'xl/worksheets/sheet1.xml': `${XML}<worksheet xmlns="${OPEN}/spreadsheetml/2006/main"><sheetData>${lines.join('')}</sheetData></worksheet>`,
  });
}

function slides() {
  const space = `xmlns:a="${OPEN}/drawingml/2006/main" xmlns:r="${REL}" xmlns:p="${OPEN}/presentationml/2006/main"`;
  const none = '<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>';
  const box = (id, y, height, size, text) =>
    `<p:sp><p:nvSpPr><p:cNvPr id="${id}" name="Text ${id}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="800000" y="${y}"/><a:ext cx="10500000" cy="${height}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="${size}"/><a:t>${text}</a:t></a:r></a:p></p:txBody></p:sp>`;
  const slide = (title, text) =>
    `${XML}<p:sld ${space}><p:cSld><p:spTree>${none}${box(2, 800000, 1200000, 4400, title)}${box(3, 2400000, 2400000, 2400, text)}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>`;
  const colour = (name, value) => `<a:${name}><a:srgbClr val="${value}"/></a:${name}>`;
  const fill = '<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>';
  const face = (name) => `<a:${name}><a:latin typeface="Arial"/><a:ea typeface=""/><a:cs typeface=""/></a:${name}>`;
  const theme = `${XML}<a:theme xmlns:a="${OPEN}/drawingml/2006/main" name="Plain"><a:themeElements><a:clrScheme name="Plain">${[
    ['dk1', '111111'], ['lt1', 'FFFFFF'], ['dk2', '333333'], ['lt2', 'EEEEEE'],
    ['accent1', 'A33D32'], ['accent2', '3D6B4F'], ['accent3', '3A5A8C'], ['accent4', 'C99A3B'],
    ['accent5', '6B4F7A'], ['accent6', '4F7A7A'], ['hlink', '3A5A8C'], ['folHlink', '6B4F7A'],
  ].map(([name, value]) => colour(name, value)).join('')}</a:clrScheme><a:fontScheme name="Plain">${face('majorFont')}${face('minorFont')}</a:fontScheme><a:fmtScheme name="Plain"><a:fillStyleLst>${fill.repeat(3)}</a:fillStyleLst><a:lnStyleLst>${`<a:ln>${fill}</a:ln>`.repeat(3)}</a:lnStyleLst><a:effectStyleLst>${'<a:effectStyle><a:effectLst/></a:effectStyle>'.repeat(3)}</a:effectStyleLst><a:bgFillStyleLst>${fill.repeat(3)}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>`;
  const map = ['bg1="lt1"', 'tx1="dk1"', 'bg2="lt2"', 'tx2="dk2"', ...[1, 2, 3, 4, 5, 6].map((i) => `accent${i}="accent${i}"`), 'hlink="hlink"', 'folHlink="folHlink"'].join(' ');
  return zip({
    '[Content_Types].xml': types({
      'ppt/presentation.xml': 'presentationml.presentation.main',
      'ppt/slideMasters/slideMaster1.xml': 'presentationml.slideMaster',
      'ppt/slideLayouts/slideLayout1.xml': 'presentationml.slideLayout',
      'ppt/slides/slide1.xml': 'presentationml.slide',
      'ppt/slides/slide2.xml': 'presentationml.slide',
      'ppt/theme/theme1.xml': 'theme',
    }),
    '_rels/.rels': links([['officeDocument', 'ppt/presentation.xml']]),
    'ppt/_rels/presentation.xml.rels': links([
      ['slideMaster', 'slideMasters/slideMaster1.xml'],
      ['slide', 'slides/slide1.xml'],
      ['slide', 'slides/slide2.xml'],
    ]),
    'ppt/presentation.xml': `${XML}<p:presentation ${space}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst><p:sldId id="256" r:id="rId2"/><p:sldId id="257" r:id="rId3"/></p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>`,
    'ppt/slideMasters/_rels/slideMaster1.xml.rels': links([
      ['slideLayout', '../slideLayouts/slideLayout1.xml'],
      ['theme', '../theme/theme1.xml'],
    ]),
    'ppt/slideMasters/slideMaster1.xml': `${XML}<p:sldMaster ${space}><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:effectLst/></p:bgPr></p:bg><p:spTree>${none}</p:spTree></p:cSld><p:clrMap ${map}/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst></p:sldMaster>`,
    'ppt/slideLayouts/_rels/slideLayout1.xml.rels': links([['slideMaster', '../slideMasters/slideMaster1.xml']]),
    'ppt/slideLayouts/slideLayout1.xml': `${XML}<p:sldLayout ${space} type="blank"><p:cSld name="Blank"><p:spTree>${none}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>`,
    'ppt/slides/_rels/slide1.xml.rels': links([['slideLayout', '../slideLayouts/slideLayout1.xml']]),
    'ppt/slides/_rels/slide2.xml.rels': links([['slideLayout', '../slideLayouts/slideLayout1.xml']]),
    'ppt/slides/slide1.xml': slide('Sorting', 'A good sort is fast and easy to check.'),
    'ppt/slides/slide2.xml': slide('Merge sort', 'Cut the list in half, sort both halves, and join them again.'),
    'ppt/theme/theme1.xml': theme,
  });
}

// ---- making them ----

const browser = await chromium.launch({ channel: 'msedge' });
try {
  const page = await browser.newPage({ deviceScaleFactor: 200 / 96 });
  const print = async (name, html) => {
    await page.setContent(STYLE + html);
    await page.evaluate(() => document.fonts.ready.then(() => {}));
    writeFileSync(temp(name), await page.pdf({ preferCSSPageSize: true, printBackground: true, tagged: false }));
  };
  const shoot = async (name, html) => {
    await page.setContent(STYLE + html);
    await page.evaluate(() => document.fonts.ready.then(() => {}));
    await page.locator('section').screenshot({ path: temp(name) });
  };

  await print('notes.pdf', NOTES);
  await print('bangla.pdf', BANGLA);
  await print('sides.pdf', SIDES.join(''));
  // `--deterministic-id`: the same pages give the same file.
  qpdf('--deterministic-id', temp('notes.pdf'), to('notes.pdf'));
  qpdf('--deterministic-id', temp('bangla.pdf'), to('bangla.pdf'));
  qpdf('--deterministic-id', '--rotate=+90:2', temp('sides.pdf'), to('turned.pdf'));
  // The passwords are written here, so nothing secret is in the files.
  qpdf('--encrypt', '--user-password=quintray', '--owner-password=quintray-owner', '--bits=256', '--', to('bangla.pdf'), to('locked.pdf'));
  qpdf('--encrypt', '--user-password=', '--owner-password=quintray-owner', '--bits=256', '--modify=none', '--extract=n', '--', to('bangla.pdf'), to('guarded.pdf'));
  writeFileSync(to('signed.pdf'), signed());

  // The table that says where everything is points to the wrong place, as after a bad download.
  // Every page is still there, so programs can repair it.
  const cut = Buffer.from(readFileSync(to('turned.pdf')).toString('latin1').replace(/startxref\s+\d+/, 'startxref\n7'), 'latin1');
  writeFileSync(to('repairable.pdf'), cut);

  // Paper is never quite straight or clean.
  const paper = ['-colorspace', 'Gray', '-attenuate', '0.25', '-seed', '7', '+noise', 'Gaussian'];
  const photos = [];
  for (const [i, lines] of SCAN.entries()) {
    await shoot(`scan-${i}.png`, printed(lines));
    magick(temp(`scan-${i}.png`), '-background', 'white', '-rotate', i ? '-0.6' : '0.8', '-gravity', 'center', '-crop', '1654x2339+0+0', '+repage', ...paper, '-quality', '55', temp(`scan-${i}.jpg`));
    const [width, height] = magick('identify', '-format', '%w %h', temp(`scan-${i}.jpg`)).toString().split(' ').map(Number);
    photos.push({ data: readFileSync(temp(`scan-${i}.jpg`)), width, height });
  }
  writeFileSync(to('scan.pdf'), scanned(photos));
  writeFileSync(to('scan.txt'), `${SCAN.map((lines) => lines.join('\n')).join('\n\n')}\n`);
  // A photo of the first page: turned by 4 degrees, on a dark table, with a shadow over one side.
  magick(
    ...[temp('scan-0.png'), '-crop', '1654x1300+0+0', '+repage', '-background', '#4a3b2e', '-rotate', '4'],
    ...['(', '+clone', '-colorspace', 'Gray', '-sparse-color', 'bilinear', '0,0 gray60 %w,0 white 0,%h gray75 %w,%h white', ')'],
    ...['-compose', 'Multiply', '-composite', '-attenuate', '0.2', '-seed', '7', '+noise', 'Gaussian', '-strip', '-quality', '70', to('page-photo.jpg')],
  );

  writeFileSync(to('letter.docx'), letter());
  writeFileSync(to('marks.xlsx'), marks());
  writeFileSync(to('slides.pptx'), slides());
} finally {
  await browser.close();
  rmSync(work, { recursive: true, force: true });
}

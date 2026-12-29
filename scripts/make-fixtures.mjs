// Draws every test file in tests/fixtures, and the colour profiles in crates/core/assets.
// Nothing in them comes from a real person or place.
// Usage: node scripts/make-fixtures.mjs
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';

const root = path.resolve(import.meta.dirname, '..');
const engines = process.env.QUINTRAY_ENGINES ?? path.resolve(root, '../tools/engines');
const folder = path.join(root, 'tests/fixtures');
const work = mkdtempSync(path.join(tmpdir(), 'quintray-fixtures-'));
mkdirSync(folder, { recursive: true });

const to = (name) => path.join(folder, name);
const temp = (name) => path.join(work, name);
const ffmpeg = (...args) =>
  execFileSync(path.join(engines, 'ffmpeg/ffmpeg.exe'), ['-v', 'error', '-y', ...args], {
    maxBuffer: 1 << 26,
  });
const magick = (...args) => execFileSync(path.join(engines, 'imagemagick/magick.exe'), args);

// ---- bytes ----

const bytes = (...list) => Buffer.from(list);
const latin = (text) => Buffer.from(text, 'latin1');
const u16 = (n) => bytes((n >> 8) & 255, n & 255);
const u32 = (n) => Buffer.concat([u16(n >>> 16), u16(n & 65535)]);
const fixed = (x) => u32(Math.round(x * 65536));
const padded = (data) => Buffer.concat([data, Buffer.alloc((4 - (data.length % 4)) % 4)]);

// ---- colour profiles ----

/** Red, green and blue as places on the map of all colours. P3 is what phone screens show. */
const P3 = [[0.5151, 0.2412, -0.0011], [0.292, 0.6922, 0.0419], [0.1571, 0.0666, 0.7841]];
const SRGB = [[0.4361, 0.2225, 0.0139], [0.3851, 0.7169, 0.0971], [0.1431, 0.0606, 0.7141]];

/** `gamma` is one number for a simple curve. Without it, the profile gets the curve of sRGB. */
function makeProfile(title, [red, green, blue], gamma) {
  const xyz = (x, y, z) => Buffer.concat([latin('XYZ \0\0\0\0'), fixed(x), fixed(y), fixed(z)]);
  const name = latin(`${title}\0`);
  const curve = gamma
    ? Buffer.concat([latin('curv\0\0\0\0'), u32(1), u16(Math.round(gamma * 256)), u16(0)])
    : Buffer.concat([
        latin('curv\0\0\0\0'),
        u32(1024),
        ...Array.from({ length: 1024 }, (_, i) => {
          const v = i / 1023;
          return u16(Math.round(65535 * (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)));
        }),
      ]);
  const tags = Object.entries({
    desc: Buffer.concat([latin('desc\0\0\0\0'), u32(name.length), name, Buffer.alloc(78)]),
    cprt: latin('text\0\0\0\0CC0\0'),
    wtpt: xyz(0.9642, 1, 0.8249),
    rXYZ: xyz(...red),
    gXYZ: xyz(...green),
    bXYZ: xyz(...blue),
    rTRC: curve,
    gTRC: curve,
    bTRC: curve,
  }).map(([key, value]) => [key, padded(value)]);
  let offset = 128 + 4 + tags.length * 12;
  const table = [u32(tags.length)];
  const data = [];
  let last;
  for (const [key, value] of tags) {
    // The three curves are the same, so they are written once.
    if (!last?.equals(value)) {
      data.push(value);
      offset += value.length;
      last = value;
    }
    table.push(latin(key), u32(offset - value.length), u32(value.length));
  }
  const header = Buffer.alloc(128);
  header.writeUInt32BE(offset, 0);
  header.writeUInt32BE(0x02400000, 8);
  header.write('mntrRGB XYZ ', 12, 'latin1');
  header.write('acsp', 36, 'latin1');
  Buffer.concat([fixed(0.9642), fixed(1), fixed(0.8249)]).copy(header, 68);
  return Buffer.concat([header, ...table, ...data]);
}

const profile = makeProfile('Quintray test P3', P3, 2.2);

// Not test files: the app needs these two. ImageMagick brings an sRGB profile of its own, but that one
// shifts every colour a little to make it look better in print.
const assets = path.join(root, 'crates/core/assets');
writeFileSync(path.join(assets, 'display-p3.icc'), makeProfile('Display P3', P3));
writeFileSync(path.join(assets, 'srgb.icc'), makeProfile('sRGB', SRGB));

// ---- what a phone writes about a photo: camera, date, place, and which way is up ----

function exif(orientation) {
  const ASCII = 2;
  const SHORT = 3;
  const LONG = 4;
  const RATIONAL = 5;
  const text = (t) => [ASCII, t.length + 1, latin(`${t}\0`)];
  const degrees = (d, m, s) => [
    RATIONAL,
    3,
    Buffer.concat([u32(d), u32(1), u32(m), u32(1), u32(s), u32(1)]),
  ];
  // Lays one directory out at `at`. Values longer than 4 bytes follow behind it.
  const directory = (at, entries) => {
    let end = at + 2 + entries.length * 12 + 4;
    const rows = [];
    const values = [];
    for (const [tag, [type, count, value]] of entries) {
      let cell = value;
      if (value.length > 4) {
        cell = u32(end);
        const even = value.length % 2 ? Buffer.concat([value, bytes(0)]) : value;
        values.push(even);
        end += even.length;
      }
      rows.push(u16(tag), u16(type), u32(count), cell, Buffer.alloc(4 - cell.length));
    }
    return { data: Buffer.concat([u16(entries.length), ...rows, u32(0), ...values]), end };
  };
  const first = (photoAt, placeAt) => [
    [0x010f, text('Quintray')],
    [0x0110, text('Quintray Test Camera')],
    [0x0112, [SHORT, 1, u16(orientation)]],
    [0x8769, [LONG, 1, u32(photoAt)]],
    [0x8825, [LONG, 1, u32(placeAt)]],
  ];
  const photo = [[0x9003, text('2026:07:14 09:30:00')]];
  // A point in the sea where nobody lives: 0 degrees north, 0 degrees east.
  const place = [
    [1, text('N')],
    [2, degrees(0, 0, 0)],
    [3, text('E')],
    [4, degrees(0, 0, 0)],
  ];
  const photoAt = directory(8, first(0, 0)).end;
  const placeAt = directory(photoAt, photo).end;
  return Buffer.concat([
    latin('MM\0*'),
    u32(8),
    directory(8, first(photoAt, placeAt)).data,
    directory(photoAt, photo).data,
    directory(placeAt, place).data,
  ]);
}

// ---- the picture: four different corners, so a wrong turn or colour shows ----

const WIDTH = 320;
const HEIGHT = 240;
const CORNER = 60;
const CORNERS = [
  [230, 50, 40], // top left, red
  [40, 190, 70], // top right, green
  [40, 80, 220], // bottom left, blue
  [250, 210, 50], // bottom right, yellow
];

/** Red, green, blue and opacity for each pixel. With `clear`, a hole in the middle. */
function draw(clear) {
  const data = Buffer.alloc(WIDTH * HEIGHT * 4);
  for (let y = 0; y < HEIGHT; y++) {
    for (let x = 0; x < WIDTH; x++) {
      const right = x >= WIDTH - CORNER;
      const low = y >= HEIGHT - CORNER;
      const corner = (x < CORNER || right) && (y < CORNER || low);
      const grey = 90 + Math.round((x / WIDTH) * 100);
      const colour = corner
        ? CORNERS[(low ? 2 : 0) + (right ? 1 : 0)]
        : [grey, grey, Math.round(60 + (y / HEIGHT) * 150)];
      const hole = clear && Math.hypot(x - WIDTH / 2, y - HEIGHT / 2) < 50;
      data.set([...colour, hole ? 0 : 255], (y * WIDTH + x) * 4);
    }
  }
  return { data, width: WIDTH, height: HEIGHT };
}

/** A quarter turn to the left. Turned back to the right it is upright again. */
function turnLeft({ data, width, height }) {
  const out = Buffer.alloc(data.length);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      data.copy(out, ((width - 1 - x) * height + y) * 4, (y * width + x) * 4, (y * width + x + 1) * 4);
    }
  }
  return { data: out, width: height, height: width };
}

function png({ data, width, height }) {
  const chunk = (type, body) => {
    const named = Buffer.concat([latin(type), body]);
    return Buffer.concat([u32(body.length), named, u32(zlib.crc32(named))]);
  };
  const rows = [];
  for (let y = 0; y < height; y++) {
    rows.push(bytes(0), data.subarray(y * width * 4, (y + 1) * width * 4));
  }
  return Buffer.concat([
    latin('\x89PNG\r\n\x1a\n'),
    chunk('IHDR', Buffer.concat([u32(width), u32(height), bytes(8, 6, 0, 0, 0)])),
    chunk('iCCP', Buffer.concat([latin('P3\0\0'), zlib.deflateSync(profile)])),
    chunk('IDAT', zlib.deflateSync(Buffer.concat(rows), { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

const solid = draw(false);
const turned = turnLeft(solid);

function pictures() {
  writeFileSync(to('photo.png'), png(draw(true)));
  writeFileSync(temp('turned.png'), png(turned));
  const plain = ['-define', 'jpeg:sampling-factor=4:4:4', '-alpha', 'off', '-quality', '92'];
  magick(temp('turned.png'), ...plain, temp('turned.jpg'));
  const jpg = readFileSync(temp('turned.jpg'));
  const note = Buffer.concat([latin('Exif\0\0'), exif(6)]);
  writeFileSync(
    to('photo.jpg'),
    Buffer.concat([jpg.subarray(0, 2), bytes(0xff, 0xe1), u16(note.length + 2), note, jpg.subarray(2)]),
  );
  magick(to('photo.png'), '-quality', '90', to('photo.webp'));
  magick(to('photo.png'), '-quality', '85', to('photo.avif'));
  magick(to('photo.png'), '-compress', 'zip', '-orient', 'TopLeft', to('photo.tiff'));
  writeFileSync(temp('solid.png'), png(solid));
  const srgb = path.join(assets, 'srgb.icc');
  magick(temp('solid.png'), '-profile', srgb, '-alpha', 'off', '-strip', `BMP3:${to('photo.bmp')}`);
  heic();
}

// ---- a HEIC as an iPhone writes it: HEVC tiles, a grid, a turn and the notes ----

function heic() {
  const TILE = 256;
  const across = Math.ceil(turned.width / TILE);
  const down = Math.ceil(turned.height / TILE);
  const box = (type, ...parts) => {
    const body = Buffer.concat(parts);
    return Buffer.concat([u32(body.length + 8), latin(type), body]);
  };
  const full = (type, version, flags, ...parts) =>
    box(type, bytes(version, flags >> 16, (flags >> 8) & 255, flags & 255), ...parts);

  const units = (stream) => {
    const found = [];
    let start = -1;
    for (let i = 0; i + 3 <= stream.length; i++) {
      if (stream[i] !== 0 || stream[i + 1] !== 0 || stream[i + 2] !== 1) continue;
      if (start >= 0) found.push([start, i]);
      start = i + 3;
      i += 2;
    }
    found.push([start, stream.length]);
    return found.map(([from, until]) => {
      let end = until;
      while (stream[end - 1] === 0) end--;
      return stream.subarray(from, end);
    });
  };

  const parameters = new Map();
  const tiles = [];
  for (let row = 0; row < down; row++) {
    for (let column = 0; column < across; column++) {
      const stream = ffmpeg(
        ...['-i', temp('turned.png'), '-frames:v', '1'],
        '-vf',
        `format=rgb24,pad=${across * TILE}:${down * TILE},crop=${TILE}:${TILE}:${column * TILE}:${row * TILE},scale=out_range=full:out_color_matrix=bt601,format=yuv420p`,
        ...['-c:v', 'libx265', '-crf', '14', '-profile:v', 'mainstillpicture', '-x265-params'],
        'keyint=1:log-level=none:info=0:range=full:colorprim=smpte432:transfer=iec61966-2-1:colormatrix=smpte170m',
        ...['-f', 'hevc', '-'],
      );
      const slices = [];
      for (const unit of units(stream)) {
        const type = (unit[0] >> 1) & 63;
        if (type >= 32 && type <= 34) parameters.set(type, unit);
        else if (type < 32) slices.push(u32(unit.length), unit);
      }
      tiles.push(Buffer.concat(slices));
    }
  }
  // The profile and level sit in the sequence parameters, behind bytes that keep start codes away.
  const sequence = parameters.get(33);
  const clean = Buffer.from([...sequence].filter((b, i, all) => !(b === 3 && i > 1 && !all[i - 1] && !all[i - 2])));
  const hvcC = box(
    'hvcC',
    bytes(1),
    clean.subarray(3, 15),
    u16(0xf000),
    bytes(0xfc, 0xfd, 0xf8, 0xf8),
    u16(0),
    bytes(0x0f, 3),
    ...[32, 33, 34].map((type) => {
      const unit = parameters.get(type);
      return Buffer.concat([bytes(0x80 | type), u16(1), u16(unit.length), unit]);
    }),
  );

  const grid = Buffer.concat([
    bytes(0, 0, down - 1, across - 1),
    u16(turned.width),
    u16(turned.height),
  ]);
  const gridId = tiles.length + 1;
  const noteId = tiles.length + 2;
  // iPhones say "turn it" twice: here for the picture, and once more in the notes. Doing both is wrong.
  const note = Buffer.concat([u32(0), exif(6)]);
  const items = [...tiles, grid, note];
  const properties = [
    hvcC,
    full('ispe', 0, 0, u32(TILE), u32(TILE)),
    full('ispe', 0, 0, u32(turned.width), u32(turned.height)),
    box('irot', bytes(3)),
    box('colr', latin('prof'), profile),
    full('pixi', 0, 0, bytes(3, 8, 8, 8)),
  ];
  const NEEDED = 0x80;
  const links = [
    ...tiles.map((_, i) => Buffer.concat([u16(i + 1), bytes(3, NEEDED | 1, 2, 5)])),
    Buffer.concat([u16(gridId), bytes(4, 3, 5, 6, NEEDED | 4)]),
  ];
  const entry = (id, type, hidden) =>
    full('infe', 2, hidden ? 1 : 0, u16(id), u16(0), latin(type), bytes(0));
  const meta = (dataAt) => {
    let at = dataAt;
    const places = items.map((item, i) => {
      const place = Buffer.concat([u16(i + 1), u16(0), u16(1), u32(at), u32(item.length)]);
      at += item.length;
      return place;
    });
    return full(
      'meta',
      ...[0, 0, full('hdlr', 0, 0, u32(0), latin('pict'), Buffer.alloc(13))],
      full('pitm', 0, 0, u16(gridId)),
      full('iloc', 0, 0, bytes(0x44, 0), u16(items.length), ...places),
      full(
        'iinf',
        ...[0, 0, u16(items.length), ...tiles.map((_, i) => entry(i + 1, 'hvc1', true))],
        entry(gridId, 'grid', false),
        entry(noteId, 'Exif', true),
      ),
      full(
        'iref',
        ...[0, 0, box('dimg', u16(gridId), u16(tiles.length), ...tiles.map((_, i) => u16(i + 1)))],
        box('cdsc', u16(noteId), u16(1), u16(gridId)),
      ),
      box('iprp', box('ipco', ...properties), full('ipma', 0, 0, u32(links.length), ...links)),
    );
  };
  const type = box('ftyp', latin('heic'), u32(0), latin('mif1heic'));
  const size = meta(0).length;
  writeFileSync(
    to('photo.heic'),
    Buffer.concat([type, meta(type.length + size + 8), box('mdat', ...items)]),
  );
}

// ---- video and sound: two seconds of moving shapes and a tone ----

function clips() {
  const exact = ['-fflags', '+bitexact', '-flags:v', '+bitexact', '-flags:a', '+bitexact'];
  const seen = ['-f', 'lavfi', '-i', 'testsrc2=s=320x240:r=25:d=2'];
  const heard = ['-f', 'lavfi', '-i', 'sine=440:r=44100:d=2'];
  const h264 = ['-c:v', 'libx264', '-preset', 'slow', '-crf', '30', '-pix_fmt', 'yuv420p'];
  const aac = ['-c:a', 'aac', '-b:a', '64k', '-ac', '2'];
  const vp9 = ['-c:v', 'libvpx-vp9', '-crf', '45', '-b:v', '0', '-c:a', 'libopus', '-b:a', '48k'];

  ffmpeg(...seen, ...heard, ...h264, ...aac, ...exact, to('clip.mp4'));
  writeFileSync(temp('words.srt'), '1\n00:00:00,200 --> 00:00:01,500\nHello, নমস্কার\n');
  ffmpeg('-i', to('clip.mp4'), '-i', temp('words.srt'), '-c', 'copy', ...exact, to('clip.mkv'));
  ffmpeg('-i', to('clip.mp4'), '-c:v', 'copy', '-c:a', 'pcm_s16le', '-ar', '22050', ...exact, to('clip.mov'));
  ffmpeg(...seen, ...heard, ...vp9, ...exact, to('clip.webm'));
  ffmpeg(...seen, ...heard, '-c:v', 'mpeg4', '-q:v', '12', '-c:a', 'libmp3lame', '-b:a', '64k', ...exact, to('clip.avi'));
  ffmpeg('-i', to('clip.mp4'), '-c', 'copy', '-an', ...exact, to('silent.mp4'));

  // A phone held upright: HEVC, and a note to turn the picture.
  ffmpeg(
    ...[...seen, ...heard, '-c:v', 'libx265', '-crf', '32', '-pix_fmt', 'yuv420p'],
    ...['-x265-params', 'log-level=none:info=0', '-tag:v', 'hvc1', ...aac, ...exact, temp('flat.mov')],
  );
  ffmpeg('-display_rotation', '-90', '-i', temp('flat.mov'), '-c', 'copy', ...exact, to('phone.mov'));

  // Written as a live recording to a pipe, so its length was never filled in.
  const live = ['-f', 'webm', '-live', '1', '-'];
  writeFileSync(to('live.webm'), ffmpeg('-i', to('clip.webm'), '-c', 'copy', ...exact, ...live));

  // Protected like a rented film. The key is written here, so nothing secret is in it.
  const key = '00112233445566778899aabbccddeeff';
  ffmpeg(
    ...['-i', to('clip.mp4'), '-c', 'copy', '-encryption_scheme', 'cenc-aes-ctr'],
    ...['-encryption_key', key, '-encryption_kid', key, ...exact, to('locked.mp4')],
  );

  const named = ['-metadata', 'title=Test tone', '-metadata', 'artist=Quintray', ...exact];
  ffmpeg(...heard, '-ac', '2', ...named, to('tone.wav'));
  ffmpeg('-i', to('tone.wav'), '-ac', '2', '-c:a', 'flac', ...named, to('tone.flac'));
  ffmpeg('-i', to('tone.wav'), ...aac, ...named, to('tone.m4a'));
  ffmpeg('-i', to('tone.wav'), '-c:a', 'libvorbis', '-q:a', '2', ...named, to('tone.ogg'));
  // Music files often have a cover, which looks like a video with one picture.
  ffmpeg('-f', 'lavfi', '-i', 'color=0xa33d32:s=64x64', '-frames:v', '1', temp('cover.png'));
  ffmpeg(
    ...['-i', to('tone.wav'), '-i', temp('cover.png'), '-map', '0:a', '-map', '1:v', '-c:v', 'copy'],
    ...['-c:a', 'libmp3lame', '-b:a', '64k', '-disposition:v', 'attached_pic', ...named, to('tone.mp3')],
  );
}

try {
  pictures();
  clips();
} finally {
  rmSync(work, { recursive: true, force: true });
}
